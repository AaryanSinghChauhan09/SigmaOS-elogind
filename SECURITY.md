# Security Policy — SigmaOS-elogind

## Reporting

Report suspected vulnerabilities privately to the repository maintainers via
GitHub Security Advisories on `AaryanSinghChauhan09/SigmaOS-elogind`.
Do not open public issues for unpatched security bugs.

## Scope

This component manages login/session state (users, sessions, seats, devices,
linger). Session fixation, privilege escalation across seats, and insecure
state-file permissions are in scope.

## Practices

- No hardcoded secrets; credentials via env vars or the SigmaOS secret manager.
- Secure defaults: fail closed on invalid state, least-privilege session files (0600), atomic state writes.
- `#![forbid(unsafe_code)]` enforced at crate root.
