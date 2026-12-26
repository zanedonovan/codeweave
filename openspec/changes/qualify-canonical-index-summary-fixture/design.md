## Decisions

Canonicalize a disposable temporary base and create a real checkout and a symlink to its parent. The requested nested path is intentionally different from the physical path; the public root guard must resolve it to the canonical physical root before the internal indexing lifecycle.

Keep the same original writer, replacement archive marker, refusal and restoration controls. Never relax held checkout or archive identity verification. Actual native macOS and Homebrew results remain independent.
