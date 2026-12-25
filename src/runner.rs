//! Runner abstraction — process liveness, signals, VT switching.

use std::io;
use std::path::Path;
use std::process::{Command, Stdio};

/// Captured command output.
#[derive(Debug, Clone)]
pub struct ProcOutput {
    /// Exit status code (0 if signal/unknown).
    pub code: i32,
    /// Stdout.
    pub stdout: String,
    /// Stderr.
    pub stderr: String,
}

/// Errors from runner operations.
#[derive(Debug, thiserror::Error)]
pub enum RunnerError {
    /// Spawn/io failure.
    #[error("io error: {0}")]
    Io(#[from] io::Error),
    /// Command failed.
    #[error("command failed: {0}")]
    Failed(String),
}

/// A spawned session process.
#[derive(Debug, Clone)]
pub struct Spawned {
    /// PID of the spawned process.
    pub pid: u32,
}

/// Executes external commands — real (`chvt`, `/proc`, `kill`) or fake in tests.
pub trait Runner {
    /// Check whether `pid` is alive.
    fn pid_alive(&self, pid: u32) -> bool;
    /// Send SIGTERM to pid (session terminate).
    fn terminate_pid(&self, pid: u32) -> Result<(), RunnerError>;
    /// Switch to VT `vt` (delegates to `chvt`).
    fn activate_vt(&self, vt: u32) -> Result<(), RunnerError>;
    /// Spawn `argv` detached (setsid) for a new session.
    fn spawn_session(&self, argv: &[String]) -> Result<Spawned, RunnerError>;
    /// Read a file, returning None when missing.
    fn read_file(&self, path: &Path) -> Option<String>;
}

/// Production runner using real system facilities.
pub struct SysRunner;

impl Runner for SysRunner {
    fn pid_alive(&self, pid: u32) -> bool {
        Path::new(&format!("/proc/{pid}")).exists()
    }

    fn terminate_pid(&self, pid: u32) -> Result<(), RunnerError> {
        let status = Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(RunnerError::Failed(format!("kill -TERM {pid}")))
        }
    }

    fn activate_vt(&self, vt: u32) -> Result<(), RunnerError> {
        let status = Command::new("chvt")
            .arg(vt.to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()?;
        if status.success() {
            Ok(())
        } else {
            Err(RunnerError::Failed(format!("chvt {vt}")))
        }
    }

    fn spawn_session(&self, argv: &[String]) -> Result<Spawned, RunnerError> {
        if argv.is_empty() {
            return Err(RunnerError::Failed("empty argv".into()));
        }
        let child = Command::new("setsid")
            .arg(&argv[0])
            .args(&argv[1..])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        Ok(Spawned { pid: child.id() })
    }

    fn read_file(&self, path: &Path) -> Option<String> {
        std::fs::read_to_string(path).ok()
    }
}

/// Test-friendly runner recording calls (interior mutability).
#[derive(Debug, Default)]
pub struct RecordingRunner {
    /// PIDs alive.
    pub alive: std::collections::BTreeSet<u32>,
    /// Terminated pids.
    pub terminated: std::sync::Mutex<Vec<u32>>,
    /// Activated VTs.
    pub vts: std::sync::Mutex<Vec<u32>>,
    /// Next spawn pid.
    pub next_pid: std::sync::Mutex<u32>,
    /// VT failure flag.
    pub vt_fails: std::sync::atomic::AtomicBool,
}

impl Runner for RecordingRunner {
    fn pid_alive(&self, pid: u32) -> bool {
        self.alive.contains(&pid)
    }
    fn terminate_pid(&self, pid: u32) -> Result<(), RunnerError> {
        self.terminated.lock().unwrap().push(pid);
        Ok(())
    }
    fn activate_vt(&self, vt: u32) -> Result<(), RunnerError> {
        if self.vt_fails.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(RunnerError::Failed("chvt denied".into()));
        }
        self.vts.lock().unwrap().push(vt);
        Ok(())
    }
    fn spawn_session(&self, _argv: &[String]) -> Result<Spawned, RunnerError> {
        let mut n = self.next_pid.lock().unwrap();
        *n += 1;
        Ok(Spawned { pid: *n })
    }
    fn read_file(&self, _path: &Path) -> Option<String> {
        None
    }
}
