//! User/session/seat/device model — elogind/loginctl-inspired.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A POSIX user known to elogind (from state db; `/etc/passwd` is authoritative upstream).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct User {
    /// Login name.
    pub name: String,
    /// Numeric uid.
    pub uid: u32,
    /// Primary gid.
    pub gid: u32,
    /// GECOS/gecos comment.
    pub gecos: String,
    /// Home directory.
    pub home: String,
    /// Login shell.
    pub shell: String,
    /// Linger enabled: user manager runs without an active session.
    #[serde(default)]
    pub linger: bool,
    /// Locked (no password login).
    #[serde(default)]
    pub locked: bool,
}

impl User {
    /// Minimal user.
    pub fn new(name: impl Into<String>, uid: u32) -> Self {
        let name = name.into();
        Self {
            home: format!("/home/{name}"),
            name,
            uid,
            gid: uid,
            gecos: String::new(),
            shell: "/bin/sh".into(),
            linger: false,
            locked: false,
        }
    }
}

/// Session lifecycle state (loginctl states).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionState {
    /// Actively logged in.
    Active,
    /// Closing.
    Closing,
    /// Fully closed.
    Closed,
    /// Online but not active (e.g. lingering services).
    Online,
}

/// A login session bound to a seat + VT.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    /// Unique session id.
    pub id: u64,
    /// User name.
    pub user: String,
    /// Seat name.
    pub seat: String,
    /// VT number, if any.
    pub vt: Option<u32>,
    /// TTY path (e.g. /dev/tty1).
    pub tty: Option<String>,
    /// Session leader PID (0 = unknown).
    pub leader_pid: u32,
    /// State.
    pub state: SessionState,
    /// Command line.
    pub command: String,
    /// Display/session type (x11, wayland, tty, unspec).
    pub kind: String,
    /// Creation time (unix seconds).
    pub created: u64,
}

/// Seat state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SeatState {
    /// Active seat.
    Active,
    /// Inactive.
    Inactive,
}

/// A seat grouping devices + sessions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Seat {
    /// Seat name (e.g. "seat0").
    pub name: String,
    /// VT number bound to the seat.
    pub vt: Option<u32>,
    /// Devices attached to this seat.
    pub devices: BTreeSet<String>,
    /// State.
    pub state: SeatState,
}

/// Device kind for tagging.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DeviceKind {
    /// DRM node.
    #[serde(rename = "drm")]
    Drm,
    /// Input device.
    #[serde(rename = "input")]
    Input,
    /// Video/VT.
    #[serde(rename = "video")]
    Video,
    /// Other.
    #[serde(rename = "other")]
    Other,
}

impl DeviceKind {
    /// Parse CLI string.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "drm" => Some(Self::Drm),
            "input" => Some(Self::Input),
            "video" => Some(Self::Video),
            "other" => Some(Self::Other),
            _ => None,
        }
    }
}

/// A device tagged to a seat.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    /// Device path.
    pub path: String,
    /// Kind.
    pub kind: DeviceKind,
    /// Owning seat name.
    pub seat: String,
    /// uaccess flag: active session may open without extra auth.
    #[serde(default)]
    pub uaccess: bool,
}

/// Whole elogind state.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct State {
    /// Users.
    pub users: Vec<User>,
    /// Sessions.
    pub sessions: Vec<Session>,
    /// Seats.
    pub seats: Vec<Seat>,
    /// Devices.
    pub devices: Vec<Device>,
    /// Next session id.
    pub next_session: u64,
    /// Next uid hint (monotonic; real uid allocation uses /etc/passwd).
    pub next_uid: u32,
}

impl State {
    /// Find user by name.
    pub fn user(&self, name: &str) -> Option<&User> {
        self.users.iter().find(|u| u.name == name)
    }
    /// Find session by id.
    pub fn session(&self, id: u64) -> Option<&Session> {
        self.sessions.iter().find(|s| s.id == id)
    }
    /// Find seat by name.
    pub fn seat(&self, name: &str) -> Option<&Seat> {
        self.seats.iter().find(|s| s.name == name)
    }
}
