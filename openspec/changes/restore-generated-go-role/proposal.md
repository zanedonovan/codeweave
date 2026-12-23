## Why
The .64 shared classifier missed the previously recognized Go basename x.generated.go, causing a real regression in the unchanged classification_includes_config_force_and_generated_test_fixture_precedence guard.

## What Changes
Restore only the explicit terminal .generated.go suffix as a hint for census and search. Preserve the existing regression test and report its original failure on the prior artifact.

## Impact
Local census and SQL ranking, not admission, provenance, source retention, or cloud behavior.
