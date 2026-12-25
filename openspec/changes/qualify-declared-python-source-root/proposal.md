## Why

Python repositories can explicitly declare top-level modules under a nonstandard source directory. The current root/relative and conventional `src` import handling does not cover that declared layout. A literal `from foo import widget` may therefore have no module-file dependency even though packaging names `foo.py` directly. Do not repair absent authority by guessing sibling imports.

## What changes

- Recognize a bounded, literal root `pyproject.toml` setuptools declaration with one direct nonstandard package directory and explicit top-level `py-modules` names.
- Emit an exact `possible_module_source_target` navigation hint for an ordinary top-level absolute `from` import. File-dependent navigation can use this hint without changing ordinary raw references, unresolved counts, member/call handling or default import search.
- Join the fixed admitted declaration and selected ordinary source bytes using portable Unix no-follow reads and exact named identity rechecks. No package installation, build, import execution, ambient search-path inference, mount-identity guarantee, or new provider. The unchanged original L8764 fixture has no packaging declaration and stays outside the profile.

## Capabilities

- `graph-semantics`: declared Python module-file source hints.
