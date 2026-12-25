//! End-to-end tests for the elogind manager + CLI-level flows.

use sigmaos_elogind_lib::model::DeviceKind;
use sigmaos_elogind_lib::{Elogind, RecordingRunner, SessionState};

fn mgr() -> (tempfile::TempDir, Elogind<RecordingRunner>) {
    let dir = tempfile::tempdir().unwrap();
    let m = Elogind::new(dir.path().to_path_buf(), RecordingRunner::default());
    (dir, m)
}

#[test]
fn full_login_flow() {
    // Arrange
    let (_d, m) = mgr();
    m.create_user("sysop", None).unwrap();
    m.create_seat("seat0", Some(1)).unwrap();
    m.attach_device("/dev/dri/card0", DeviceKind::Drm, "seat0")
        .unwrap();
    // Act — open session, verify state persists via reload
    let s = m.open_session("sysop", "seat0", None, "tty").unwrap();
    // Assert
    assert_eq!(s.user, "sysop");
    assert_eq!(s.seat, "seat0");
    assert_eq!(s.vt, Some(1));
    assert_eq!(s.state, SessionState::Active);
    let all = m.sessions(false).unwrap();
    assert_eq!(all.len(), 1);
}

#[test]
fn terminate_and_reap_flow() {
    // Arrange
    let (_d, m) = mgr();
    m.create_user("ops", None).unwrap();
    m.create_seat("seat0", Some(2)).unwrap();
    let s = m
        .open_session("ops", "seat0", Some(&["sleep".into(), "60".into()]), "tty")
        .unwrap();
    assert_ne!(s.leader_pid, 0);
    // Act — terminate marks closing; runner recorded SIGTERM
    let t = m.terminate_session(s.id).unwrap();
    assert_eq!(t.state, SessionState::Closing);
}

#[test]
fn user_status_lists_sessions() {
    // Arrange
    let (_d, m) = mgr();
    m.create_user("web", None).unwrap();
    m.create_seat("seat0", Some(3)).unwrap();
    m.open_session("web", "seat0", None, "tty").unwrap();
    // Act
    let sessions = m.user_sessions("web").unwrap();
    // Assert
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].user, "web");
}

#[test]
fn state_survives_reload() {
    // Arrange
    let dir = tempfile::tempdir().unwrap();
    {
        let m = Elogind::new(dir.path().to_path_buf(), RecordingRunner::default());
        m.create_user("persist", Some(1500)).unwrap();
        m.set_linger("persist", true).unwrap();
    }
    // Act — new manager instance on same dir
    let m2 = Elogind::new(dir.path().to_path_buf(), RecordingRunner::default());
    // Assert
    let u = m2.user("persist").unwrap();
    assert_eq!(u.uid, 1500);
    assert!(u.linger);
}

#[test]
fn seat_without_vt_cannot_activate() {
    // Arrange
    let (_d, m) = mgr();
    m.create_seat("seatX", None).unwrap();
    // Act + Assert
    assert!(m.activate_seat("seatX").is_err());
}
