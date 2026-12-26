## Decisions

Use exclusive file creation and directory creation to probe actual duplicate spelling support in the disposable fixture, not an operating-system name. If creation returns AlreadyExists, independently verify device and inode equality plus directory entries that retain only the original spelling. All other failures remain failures.

Use a distinct temporary filename for a reversible two-step rename, then check actual enumerated spelling, rejected fallback, unchanged source reference, fresh/warm agreement, and exact snapshot restoration. Preserve all hidden competitor, symlink, hard-link, and recovery controls on every filesystem.

No product resolver change or release qualification is implied by a local Linux test.
