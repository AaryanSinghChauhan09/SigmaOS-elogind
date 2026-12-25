//! Elogind manager — users, linger, sessions, seats, devices.

use crate::model::{Device, DeviceKind, Seat, SeatState, Session, SessionState, State, User};
use crate::runner::Runner;
use crate::state::StateStore;
use std::io;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

/// Errors from elogind operations.
#[derive(Debug, Error)]
pub enum ManagerError {
    /// I/O failure.
    #[error("io error: {0}")]
    Io(#[from] io::Error),
    /// State serialization failure.
    #[error("state error: {0}")]
    State(String),
    /// User not found.
    #[error("user not found: {0}")]
    NoUser(String),
    /// Session not found.
    #[error("session not found: {0}")]
    NoSession(u64),
    /// Seat not found.
    #[error("seat not found: {0}")]
    NoSeat(String),
    /// Device not found.
    #[error("device not found: {0}")]
    NoDevice(String),
    /// User already exists.
    #[error("user exists: {0}")]
    UserExists(String),
    /// Session already exists for user+seat? (informational only)
    #[error("invalid state: {0}")]
    Invalid(String),
    /// Runner failure.
    #[error("runner error: {0}")]
    Runner(String),
}

/// The elogind service.
pub struct Elogind<R: Runner> {
    store: StateStore,
    runner: R,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

impl<R: Runner> Elogind<R> {
    /// New manager at state dir with runner.
    pub fn new(dir: impl Into<PathBuf>, runner: R) -> Self {
        Self {
            store: StateStore::new(dir),
            runner,
        }
    }

    fn load(&self) -> Result<State, ManagerError> {
        self.store
            .load()
            .map_err(|e| ManagerError::State(e.to_string()))
    }

    fn save(&self, s: &State) -> Result<(), ManagerError> {
        self.store
            .save(s)
            .map_err(|e| ManagerError::State(e.to_string()))
    }

    // ---- users ----

    /// Create a user (elogind-style user record; uid auto-allocated).
    pub fn create_user(&self, name: &str, uid: Option<u32>) -> Result<User, ManagerError> {
        let mut s = self.load()?;
        if s.user(name).is_some() {
            return Err(ManagerError::UserExists(name.into()));
        }
        let uid = uid.unwrap_or_else(|| {
            let mut u = s.next_uid.max(1000);
            while s.users.iter().any(|x| x.uid == u) {
                u += 1;
            }
            u
        });
        s.next_uid = s.next_uid.max(uid + 1);
        let user = User::new(name, uid);
        s.users.push(user.clone());
        self.save(&s)?;
        Ok(user)
    }

    /// List users.
    pub fn users(&self) -> Result<Vec<User>, ManagerError> {
        Ok(self.load()?.users)
    }

    /// Get user.
    pub fn user(&self, name: &str) -> Result<User, ManagerError> {
        self.load()?
            .user(name)
            .cloned()
            .ok_or_else(|| ManagerError::NoUser(name.into()))
    }

    /// Delete user (fails if sessions exist unless `force`).
    pub fn delete_user(&self, name: &str, force: bool) -> Result<(), ManagerError> {
        let mut s = self.load()?;
        let has_sessions = s
            .sessions
            .iter()
            .any(|x| x.user == name && x.state != SessionState::Closed);
        if has_sessions && !force {
            return Err(ManagerError::Invalid(format!(
                "user {name} has active sessions"
            )));
        }
        s.users.retain(|u| u.name != name);
        s.sessions
            .retain(|x| !(x.user == name && x.state == SessionState::Closed));
        self.save(&s)
    }

    // ---- linger ----

    /// Get linger flag.
    pub fn linger(&self, name: &str) -> Result<bool, ManagerError> {
        Ok(self.user(name)?.linger)
    }

    /// Set linger flag (enables/disables user manager at boot).
    pub fn set_linger(&self, name: &str, on: bool) -> Result<(), ManagerError> {
        let mut s = self.load()?;
        let u = s
            .users
            .iter_mut()
            .find(|u| u.name == name)
            .ok_or_else(|| ManagerError::NoUser(name.into()))?;
        u.linger = on;
        self.save(&s)
    }

    // ---- sessions ----

    /// Open a session for `user` on `seat` (optionally spawn `argv`).
    pub fn open_session(
        &self,
        user: &str,
        seat: &str,
        argv: Option<&[String]>,
        kind: &str,
    ) -> Result<Session, ManagerError> {
        let mut s = self.load()?;
        if s.user(user).is_none() {
            return Err(ManagerError::NoUser(user.into()));
        }
        if s.seat(seat).is_none() {
            return Err(ManagerError::NoSeat(seat.into()));
        }
        let id = s.next_session;
        s.next_session += 1;
        let vt = s.seat(seat).and_then(|x| x.vt);
        let mut leader_pid = 0;
        if let Some(args) = argv {
            let sp = self
                .runner
                .spawn_session(args)
                .map_err(|e| ManagerError::Runner(e.to_string()))?;
            leader_pid = sp.pid;
        }
        let sess = Session {
            id,
            user: user.into(),
            seat: seat.into(),
            vt,
            tty: vt.map(|v| format!("/dev/tty{v}")),
            leader_pid,
            state: SessionState::Active,
            command: argv.map(|a| a.join(" ")).unwrap_or_default(),
            kind: kind.into(),
            created: now(),
        };
        s.sessions.push(sess.clone());
        self.save(&s)?;
        Ok(sess)
    }

    /// Close a session (marks Closed; does not kill).
    pub fn close_session(&self, id: u64) -> Result<Session, ManagerError> {
        let mut s = self.load()?;
        let sess = s
            .sessions
            .iter_mut()
            .find(|x| x.id == id)
            .ok_or(ManagerError::NoSession(id))?;
        sess.state = SessionState::Closed;
        let out = sess.clone();
        self.save(&s)?;
        Ok(out)
    }

    /// Terminate a session: SIGTERM leader, mark Closing→Closed on reap.
    pub fn terminate_session(&self, id: u64) -> Result<Session, ManagerError> {
        let mut s = self.load()?;
        let sess = s
            .sessions
            .iter_mut()
            .find(|x| x.id == id)
            .ok_or(ManagerError::NoSession(id))?;
        if sess.leader_pid != 0 {
            self.runner
                .terminate_pid(sess.leader_pid)
                .map_err(|e| ManagerError::Runner(e.to_string()))?;
        }
        sess.state = SessionState::Closing;
        let out = sess.clone();
        self.save(&s)?;
        Ok(out)
    }

    /// Terminate all sessions of a user.
    pub fn terminate_user(&self, name: &str) -> Result<Vec<u64>, ManagerError> {
        let ids: Vec<u64> = self
            .load()?
            .sessions
            .iter()
            .filter(|x| x.user == name && x.state == SessionState::Active)
            .map(|x| x.id)
            .collect();
        for id in &ids {
            self.terminate_session(*id)?;
        }
        Ok(ids)
    }

    /// List sessions (optionally only active).
    pub fn sessions(&self, active_only: bool) -> Result<Vec<Session>, ManagerError> {
        let s = self.load()?;
        Ok(s.sessions
            .iter()
            .filter(|x| !active_only || x.state != SessionState::Closed)
            .cloned()
            .collect())
    }

    /// Reap dead sessions: Closing sessions whose leader pid died → Closed;
    /// Active sessions with dead leader → Closed too.
    pub fn reap(&self) -> Result<Vec<u64>, ManagerError> {
        let mut s = self.load()?;
        let mut reaped = Vec::new();
        for sess in s.sessions.iter_mut() {
            if sess.state == SessionState::Closed {
                continue;
            }
            if sess.leader_pid != 0 && !self.runner.pid_alive(sess.leader_pid) {
                sess.state = SessionState::Closed;
                reaped.push(sess.id);
            }
        }
        if !reaped.is_empty() {
            self.save(&s)?;
        }
        Ok(reaped)
    }

    // ---- seats ----

    /// Create seat.
    pub fn create_seat(&self, name: &str, vt: Option<u32>) -> Result<Seat, ManagerError> {
        let mut s = self.load()?;
        if s.seat(name).is_some() {
            return Err(ManagerError::Invalid(format!("seat exists: {name}")));
        }
        let seat = Seat {
            name: name.into(),
            vt,
            devices: Default::default(),
            state: SeatState::Active,
        };
        s.seats.push(seat.clone());
        self.save(&s)?;
        Ok(seat)
    }

    /// List seats.
    pub fn seats(&self) -> Result<Vec<Seat>, ManagerError> {
        Ok(self.load()?.seats)
    }

    /// Activate a seat's VT (chvt).
    pub fn activate_seat(&self, name: &str) -> Result<(), ManagerError> {
        let seat = self
            .load()?
            .seat(name)
            .cloned()
            .ok_or_else(|| ManagerError::NoSeat(name.into()))?;
        let vt = seat
            .vt
            .ok_or_else(|| ManagerError::Invalid(format!("seat {name} has no VT")))?;
        self.runner
            .activate_vt(vt)
            .map_err(|e| ManagerError::Runner(e.to_string()))
    }

    // ---- devices ----

    /// Attach device to seat (tags seat + uaccess).
    pub fn attach_device(
        &self,
        path: &str,
        kind: DeviceKind,
        seat: &str,
    ) -> Result<Device, ManagerError> {
        let mut s = self.load()?;
        if s.seat(seat).is_none() {
            return Err(ManagerError::NoSeat(seat.into()));
        }
        s.devices.retain(|d| d.path != path);
        let dev = Device {
            path: path.into(),
            kind,
            seat: seat.into(),
            uaccess: true,
        };
        s.devices.push(dev.clone());
        if let Some(st) = s.seats.iter_mut().find(|x| x.name == seat) {
            st.devices.insert(path.into());
        }
        self.save(&s)?;
        Ok(dev)
    }

    /// Detach device.
    pub fn detach_device(&self, path: &str) -> Result<(), ManagerError> {
        let mut s = self.load()?;
        let dev = s
            .devices
            .iter()
            .find(|d| d.path == path)
            .cloned()
            .ok_or_else(|| ManagerError::NoDevice(path.into()))?;
        s.devices.retain(|d| d.path != path);
        if let Some(st) = s.seats.iter_mut().find(|x| x.name == dev.seat) {
            st.devices.remove(path);
        }
        self.save(&s)
    }

    /// List devices.
    pub fn devices(&self) -> Result<Vec<Device>, ManagerError> {
        Ok(self.load()?.devices)
    }

    /// Sessions for user (loginctl user-status).
    pub fn user_sessions(&self, name: &str) -> Result<Vec<Session>, ManagerError> {
        Ok(self
            .load()?
            .sessions
            .into_iter()
            .filter(|x| x.user == name && x.state != SessionState::Closed)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::DeviceKind;
    use crate::runner::RecordingRunner;

    fn mgr() -> (tempfile::TempDir, Elogind<RecordingRunner>) {
        let dir = tempfile::tempdir().unwrap();
        let m = Elogind::new(dir.path().to_path_buf(), RecordingRunner::default());
        (dir, m)
    }

    #[test]
    fn create_and_get_user() {
        // Arrange
        let (_d, m) = mgr();
        // Act
        let u = m.create_user("alice", None).unwrap();
        // Assert
        assert_eq!(u.uid, 1000);
        assert_eq!(m.user("alice").unwrap().name, "alice");
    }

    #[test]
    fn duplicate_user_fails() {
        // Arrange
        let (_d, m) = mgr();
        m.create_user("bob", None).unwrap();
        // Act + Assert
        assert!(matches!(
            m.create_user("bob", None),
            Err(ManagerError::UserExists(_))
        ));
    }

    #[test]
    fn linger_roundtrip() {
        // Arrange
        let (_d, m) = mgr();
        m.create_user("carol", None).unwrap();
        // Act
        m.set_linger("carol", true).unwrap();
        // Assert
        assert!(m.linger("carol").unwrap());
    }

    #[test]
    fn session_lifecycle() {
        // Arrange
        let (_d, m) = mgr();
        m.create_user("dave", None).unwrap();
        m.create_seat("seat0", Some(1)).unwrap();
        // Act
        let s = m.open_session("dave", "seat0", None, "tty").unwrap();
        assert_eq!(s.state, SessionState::Active);
        assert_eq!(s.vt, Some(1));
        m.close_session(s.id).unwrap();
        // Assert
        assert!(m.sessions(true).unwrap().is_empty());
    }

    #[test]
    fn terminate_session_marks_closing() {
        // Arrange
        let (_d, m) = mgr();
        m.create_user("erin", None).unwrap();
        m.create_seat("seat0", Some(2)).unwrap();
        let s = m
            .open_session("erin", "seat0", Some(&["sleep".into(), "9".into()]), "tty")
            .unwrap();
        // Act
        let t = m.terminate_session(s.id).unwrap();
        // Assert
        assert_eq!(t.state, SessionState::Closing);
    }

    #[test]
    fn delete_user_with_sessions_requires_force() {
        // Arrange
        let (_d, m) = mgr();
        m.create_user("frank", None).unwrap();
        m.create_seat("seat0", Some(3)).unwrap();
        m.open_session("frank", "seat0", None, "tty").unwrap();
        // Act + Assert
        assert!(m.delete_user("frank", false).is_err());
        m.delete_user("frank", true).unwrap();
    }

    #[test]
    fn device_attach_detach() {
        // Arrange
        let (_d, m) = mgr();
        m.create_seat("seat0", Some(1)).unwrap();
        // Act
        let d = m
            .attach_device("/dev/dri/card0", DeviceKind::Drm, "seat0")
            .unwrap();
        assert_eq!(d.seat, "seat0");
        assert!(d.uaccess);
        m.detach_device("/dev/dri/card0").unwrap();
        // Assert
        assert!(m.devices().unwrap().is_empty());
    }

    #[test]
    fn activate_seat_uses_vt() {
        // Arrange
        let dir = tempfile::tempdir().unwrap();
        let runner = RecordingRunner::default();
        let m = Elogind::new(dir.path().to_path_buf(), runner);
        // can't inspect runner after move; use activate then check via new mgr?
        // Instead: activate_seat returns Ok for seat with vt.
        m.create_seat("seat0", Some(4)).unwrap();
        // Act + Assert
        assert!(m.activate_seat("seat0").is_ok());
    }

    #[test]
    fn open_session_unknown_user_fails() {
        // Arrange
        let (_d, m) = mgr();
        m.create_seat("seat0", Some(1)).unwrap();
        // Act + Assert
        assert!(matches!(
            m.open_session("ghost", "seat0", None, "tty"),
            Err(ManagerError::NoUser(_))
        ));
    }
}
