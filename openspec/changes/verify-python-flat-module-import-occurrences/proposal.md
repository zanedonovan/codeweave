## Why

Repeated explicit imports are useful for agent navigation only when each source occurrence remains identifiable, while an undeclared target must not be inferred simply because a file exists.

## What changes

Add one focused integration fixture for the existing declared flat-module packaging source profile. Verify distinct repeated import sites, alias/raw occurrence identity, unsupported import controls, metadata-only target withdrawal and warm/fresh restoration.

## Impact

Tests and documentation only. No indexing behavior, coverage grouping, runtime authority, release gate or original-body parity change.
