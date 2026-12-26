## Why

The native packaged-candidate run passed both Linux builds but the PHP include fallback fixture failed on both macOS architectures before asserting graph behavior. Its duplicate-case directory setup assumed case-sensitive storage, and its next duplicate-case file write could overwrite the existing target on a case-insensitive volume.

## What Changes

- Preserve physical duplicate-case collision controls where the filesystem permits distinct entries.
- Verify alias identity without overwriting or deleting it where the filesystem refuses duplicate creation.
- Exercise mismatched physical spelling and exact restoration on every target filesystem.
- Keep production graph behavior and existing release gates unchanged.
