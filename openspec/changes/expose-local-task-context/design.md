## Approach

Use a separate local explicit catalog grant, following the navigation tool's read admission and cancellation path. The request names only the exact published revision and existing context options; no caller repo or checkout path is allowed. Validate the same core context arguments before worker admission, then perform revision validation and invoke the existing task-context projection under one cancellable read view. Return compact JSON under the existing context output limit.

## Alternatives and limits

Adding a normal tool to `--tools all` or to HTTP would expand the established catalog. Adding a second tool to `--local-navigation` would change that catalog contract. The separate grant can coexist with other explicit local profiles; task context itself remains archive-only, even if ordinary node/explore uses local source freshness. Existing CLI retains its current presentation (JSON or Markdown); MCP exposes only the typed projection. Exact revision must be rediscovered after publication. Source is only the existing retained, displayable indexed content, not live files, compiler execution or a proof of runtime behavior.
