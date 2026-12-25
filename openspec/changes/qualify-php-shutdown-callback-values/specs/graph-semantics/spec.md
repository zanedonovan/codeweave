## ADDED Requirements

### Requirement: Resolve explicit PHP shutdown callback values through an anchored load

The PHP callback lane SHALL publish a heuristic reference for a direct first-statement bare global `register_shutdown_function` with exactly one positional unescaped single-quoted identifier. The unique caller and global provider SHALL have zero arguments and explicit void signatures, with the provider in the anchored distinct local `require_once` target. The indexer MUST NOT infer invocation, autoload or runtime dispatch, alter raw extraction, or broaden `usort`.

#### Scenario: Exact registration source and target

- **WHEN** the clean initial direct require_once joins the admitted distinct PHP file and exact raw callback token, caller and signature-compatible provider are unique
- **THEN** the existing file import is preserved and a heuristic reference is published at the observed quote with fnRef, raw identity and runtimeVerified false; no invocation is inferred.

#### Scenario: Unsupported or ambiguous registration evidence

- **WHEN** the load or declaration is missing, conditional, nested, ambiguous, unsupported, or the provider signature does not match, SCIP covers an endpoint, a builtin is shadowed, or value references are disabled
- **THEN** the shutdown callback relation SHALL be withheld without changing the existing independent imports or inferring an alternative target.

#### Scenario: Change or retraction

- **WHEN** the qualifying declaration, registration, load, or value setting changes or is removed
- **THEN** publication SHALL retract or restore the exact reference and agree with a fresh index, and a subsequent unchanged index remains a no-op.
