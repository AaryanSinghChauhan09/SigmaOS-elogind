# SigmaOS-elogind — Status

> **Last Inspected:** 2026-12-25 | **Component ID:** `sigmaos-elogind` | **License:** `GPL-3.0-or-later`

## 1. Current Working Status

- **Description:** elogind-compatible login/session manager — users, sessions, seats, devices, linger (loginctl/logind-inspired)
- **Working State**: Working — loginctl-style CLI verified end-to-end
- **Declared Maturity**: Beta
- **Test Evidence**: 14 tests green (manager lifecycle/linger/terminate/reap/device + e2e flows); CLI smoke-tested (create-user/seat/session/linger/--json)
- **Next Milestone**: D-Bus `org.freedesktop.login1` API surface; `/etc/passwd` read-through user DB; polkit authorization
- **CI Workflows**: Not yet — candidate for `cargo test` matrix in `.github/workflows/`
- **Git State**: Local commit; GitHub repo creation pending (rate limit)

## 2. What's implemented

Users + linger · sessions (open/close/terminate/reap) · seats + VT activate ·
device tagging with uaccess · atomic JSON state · loginctl-style CLI with
`--json`.

## 3. Architecture

`model`/`state`/`runner`/`manager` modules; `Runner` trait isolates real
syscalls (`/proc`, `chvt`, `setsid`, `kill`) from test doubles.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Beta`
- **Next milestone:** D-Bus logind API surface (org.freedesktop.login1) and /etc/passwd-backed user DB
- **Test evidence:** 14 tests: manager lifecycle/linger/terminate/reap/device tests + e2e flows; CLI verified end-to-end (user/seat/session/linger/json)
- Declared next milestone: D-Bus logind API surface (org.freedesktop.login1) and /etc/passwd-backed user DB
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
