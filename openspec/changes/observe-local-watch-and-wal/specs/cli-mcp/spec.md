## ADDED Requirements

### Requirement: Evaluate watch policy before side effects
Native watch or daemon startup SHALL refuse an explicit SPANNERCG_NO_WATCH=1. When neither explicitly disabled nor forced, it SHALL refuse WSL Windows drive mount roots. It MUST NOT treat /mnt/wsl, other Linux mounts or a native WSL home directory as a Windows drive.

#### Scenario: Explicit disabling overrides force
- **WHEN** disable and force are both 1
- **THEN** startup fails with the disabling reason before graph publication, archive creation or endpoint binding.

#### Scenario: Polling cannot mask a missed notification
- **WHEN** a real source file is added after readiness and the reconciliation interval exceeds the deadline
- **THEN** a current graph query observes the new symbol following the native notification.
