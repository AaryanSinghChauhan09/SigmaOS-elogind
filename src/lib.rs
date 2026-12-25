//! SigmaOS-elogind — elogind-compatible login/session manager.
//!
//! Users (with linger), sessions, seats, and device tagging with
//! loginctl-style semantics. Mechanism layer: state machine + runner
//! abstraction; real VT switching delegates to `chvt`, session spawn to
//! `setsid`, termination to `kill -TERM`, liveness via `/proc`.
#![forbid(unsafe_code)]

pub mod manager;
pub mod model;
pub mod runner;
pub mod state;

pub use manager::{Elogind, ManagerError};
pub use model::{Device, DeviceKind, Seat, SeatState, Session, SessionState, State, User};
pub use runner::{ProcOutput, RecordingRunner, Runner, RunnerError, Spawned, SysRunner};
pub use state::StateStore;
