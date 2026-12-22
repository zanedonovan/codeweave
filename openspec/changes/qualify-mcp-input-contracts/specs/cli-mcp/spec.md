## ADDED Requirements
### Requirement: Preserve typed input and discoverability boundaries
A configured endpoint SHALL advertise and invoke only authorized tools and SHALL expose read-only annotations on every listed tool. It SHALL refuse ill-typed and out-of-range arguments without widening the selected project. Measurements MUST distinguish reference errors, native protocol refusals, skipped cases and independently tested bounds.
#### Scenario: An agent submits a valid request after a refusal
- **WHEN** a scoped session refuses a malformed request and the agent submits a valid search with limit 100 against 3,000 matching symbols
- **THEN** the same session returns at most 100 results and reports truncation, without granting more tools or filesystem access.
