## Why
The measured unchanged local-receiver Java fixture uses a package-private ordinary method and constructor accessible to a second top-level class in the same source file, but the edge is absent.
## What Changes
Support the locally constructed same-unit receiver only after matching the Java declaration, raw use and actual compatible niladic member.
## Impact
Existing native Java factory bridge; no dependency or classpath construction, no assertion about execution.
