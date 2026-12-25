## ADDED Requirements

### Requirement: Explicit local application validation presentation

The local stdio server SHALL offer a default-off `--tool-validation-result` option. After catalog authorization, an ordinary tool's existing argument-validator rejection MUST return an MCP tool result with `isError: true` and one safe diagnostic. Validation MUST remain unchanged. The rejection MUST occur before read-worker admission or archive access, without executing the query or returning successful graph data.

#### Scenario: An authorized ordinary request violates validation

- **WHEN** an explicitly opted-in local stdio caller supplies missing or invalid required arguments, unknown properties, invalid types, over-limit text or out-of-range values
- **THEN** the existing validator rejects the request and a complete error tool result reports the failure without echoing untrusted values or unknown field names

#### Scenario: Required non-empty text

- **WHEN** a required query or symbol is rejected as missing, wrong-type or blank in the explicit profile
- **THEN** safe diagnostic feedback includes the non-empty-string expectation selected from the actual validation failure category, without permitting the invalid request; default diagnostics and other validation categories remain unchanged

#### Scenario: No query or worker required for rejection

- **WHEN** an authorized ordinary request is rejected during application validation, including when a read worker or archive would otherwise be unavailable
- **THEN** the profile returns the error result before worker or archive access and without a retry or successful response

### Requirement: Preserve protocol, catalog and authority boundaries

This explicit presentation option MUST NOT alter ordinary catalog discovery or grants, default protocol invalid-params behavior, unknown/disabled-tool authorization, local navigation typed denials, malformed SDK/frame errors, remote HTTP/connect/auth handling, cancellation, repository or checkout authority, or existing argument bounds. It MUST NOT be implicitly enabled by other transports or generated configurations.

#### Scenario: Ordinary default or non-profile transport

- **WHEN** a request is made without the explicit local stdio option or through HTTP or connect
- **THEN** the original protocol/application failure distinctions and tool authorization remain unchanged

#### Scenario: Unauthorized, malformed or separately scoped request

- **WHEN** the tool is unknown/disabled, local navigation rejects its typed input, a frame is malformed, authorization fails, cancellation or authority checks refuse a read
- **THEN** existing failure semantics remain unchanged and no graph or filesystem access is newly granted

#### Scenario: A valid authorized request

- **WHEN** ordinary application validation accepts the request
- **THEN** either local presentation mode follows the existing read path and returns its unchanged result and output bounds
