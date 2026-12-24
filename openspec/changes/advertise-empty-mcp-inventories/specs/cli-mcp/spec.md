## ADDED Requirements
### Requirement: Discoverable empty MCP inventories
The server SHALL advertise resource and prompt capabilities through the official SDK and return empty resource, resource-template and prompt inventories without next cursors.
#### Scenario: Discovery over supported transports
- **WHEN** a client successfully negotiates the pinned SDK lifecycle and requests these inventories over stdio, authenticated HTTP/SSE or the configured bridge
- **THEN** the SDK returns empty inventories without reading an archive or checkout, under its negotiated protocol version.
#### Scenario: Bridge with a richer remote service
- **WHEN** the configured remote advertises nonempty resource or prompt inventories
- **THEN** the bridge still returns only its own empty inventories and never forwards these inventory requests.
### Requirement: Empty inventories confer no access authority
The new discovery capabilities MUST NOT grant resource retrieval, subscription, prompt retrieval, additional graph tools or host filesystem access.
#### Scenario: Unsupported content request
- **WHEN** a client asks to read, subscribe to or unsubscribe from a resource, use modern subscriptions/listen, get a prompt, or supplies an arbitrary URI or prompt name
- **THEN** the SDK rejects the unsupported method without returning content or forwarding the request.
#### Scenario: Unauthenticated transport
- **WHEN** an HTTP discovery request lacks correct authorization or violates the server's Origin policy
- **THEN** the existing ingress rejection remains in force.
