## Why

The original project-config and CLI index-command bodies can be replayed against the packaged executable, but the original reference launcher depends on compiled upstream output. A stale local dist is not evidence that the measured reference comes from the pinned source.

## What Changes

- Reuse the full-local workflow's existing upstream build through an owned, source-bound receipt producer.
- Add the 20 configuration/index-command invocations to the current archive registry with exact input, launcher, command and source assertion identities.
- Preserve the explicit cache-only case and preassertion refusals as unqualified raw outcomes.

## Impact

Quality verification only. No extra hosted reference build, default configuration policy change, denominator reduction or release approval.
