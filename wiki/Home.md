# SigmaOS-elogind

elogind-compatible login/session manager — users, sessions, seats, devices, linger (loginctl/logind-inspired)

**Status:** Beta · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `sigmaos-elogind`
- **Depends on:** `SigmaOS-system`
- **Test evidence:** `14 tests: manager lifecycle/linger/terminate/reap/device tests + e2e flows; CLI verified end-to-end (user/seat/session/linger/json)`
- **Next milestone:** D-Bus logind API surface (org.freedesktop.login1) and /etc/passwd-backed user DB

## Modules

- `manager`
- `model`
- `runner`
- `state`

## Overview

elogind-compatible login/session manager — users, sessions, seats, devices,
and linger, with a loginctl-style CLI.

- **Category:** System Services
- **Engine:** elogind-inspired (mechanism layer, not a logind clone)
- **Tier:** 2
- **Language:** Rust
- **Provides:** `sigmaos-elogind`

Part of the [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS)
multi-repository component ecosystem.

## What it does

- **Users** — create/delete/list user records with uid allocation and
  `locked`/`linger` flags.
- **Linger** — per-user flag controlling whether the user manager persists
  without an active session (loginctl `enable-linger` semantics).
- **Sessions** — open/close/terminate sessions bound to seat+VT; session
  leaders spawned detached via `setsid`; termination via `kill -TERM`;
  dead-PID reaping via `/proc`.
- **Seats** — seat records with VT binding and device sets; `activate`
  switches VT via `chvt`.
- **Devices** — DRM/input/video/other tagging to seats with `uaccess` flag.
- **State** — atomic JSON persistence (`tmp`+`rename`) under
  `/var/lib/elogind` (override with `--state-dir`/`SIGMAOS_ELOGIND_STATE`).

## CLI (loginctl subset)

```sh
sigmaos-elogind list-users|list-sessions|list-seats|list-devices
sigmaos-elogind user-status NAME | session-status ID
sigmaos-elogind create-user NAME [--uid N] | delete-user NAME [--force]
sigmaos-elogind linger NAME [--on|--off]
sigmaos-elogind create-seat NAME [--vt N] | activate SEAT
sigmaos-elogind open-session USER SEAT [--kind K] [-- CMD...]
sigmaos-elogind close-session ID | terminate-session ID | terminate-user NAME
sigmaos-elogind attach-device PATH KIND SEAT | detach-device PATH
sigmaos-elogind reap | status
sigmaos-elogind --json <any command>
```

## Architecture

`model.rs` (User/Session/Seat/Device/State) · `state.rs` (atomic JSON store) ·
`runner.rs` (`Runner` trait: `SysRunner` real `/proc`+`chvt`+`setsid`+`kill`,
`RecordingRunner` for tests) · `manager.rs` (`Elogind<R>` service) ·
`main.rs` (clap CLI).

## Honest limits

- No D-Bus `org.freedesktop.login1` API yet — CLI/state layer only.
- User records live in elogind's own state DB; `/etc/passwd` integration is a
  next milestone (read-through, not shadow-write).
- No polkit authorization checks; VT switching requires appropriate privileges.

## Build & Test

```sh
cargo build && cargo test   # 14 tests
cargo clippy --all-targets -- -D warnings && cargo fmt --check
```

## License

GPL-3.0-or-later — see [LICENSE](../LICENSE).

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-elogind)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
