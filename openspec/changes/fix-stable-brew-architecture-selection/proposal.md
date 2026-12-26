## Why

The generated stable Homebrew formula declared both target architectures in one array, but Homebrew's single-architecture requirement consumes only the first entry. The actual four-target packaged candidate at `b6a5bfb` (run 51956046829, attempt 1) installed and passed tests on both ARM hosts; both x86_64 install logs reported that ARM64 was required, after successful native production and archive verification.

## What changes

Declare the matching scalar 64-bit requirement inside each of the four existing OS/architecture URL branches. Keep the four verified artifact URLs, checksums, native file headers, client assets, and release/publication gates unchanged.

## Impact

Fix stable package selection for the supported x86_64 targets without widening architecture admission or substituting a source build. Actual corrected four-host candidate installation is a separate qualification; unsupported Homebrew configurations remain unsupported.
