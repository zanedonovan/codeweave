## ADDED Requirements

### Requirement: Prompt intent is not graph evidence
The explicitly invoked prompt hook SHALL return only bounded declaration metadata corroborated in a single authorized snapshot. It SHALL NOT return prompt text or source bodies, use event-supplied paths to select a project, modify an index or install a client hook.

#### Scenario: An identifier-shaped brand
- **WHEN** a prompt names a brand not declared in the selected graph
- **THEN** the hook emits no context even if a sibling repository has that declaration.

#### Scenario: Structural question in another language
- **WHEN** the prompt requests a call chain and names a published declaration
- **THEN** a bounded hint can cite its actual name, file, line and revision without emitting the prompt or stored source.

#### Scenario: Ordinary names in prose
- **WHEN** two independent prose words describe one declaration or a word forms a rare corroborated cluster
- **THEN** only grounded candidates may be emitted; a lone coincidental segment, an import, or a filename is insufficient.

#### Scenario: Unexpected event
- **WHEN** the event is malformed, oversized, for another hook, or no unique authorized repository is available
- **THEN** the adapter gives no prompt context and does not discover or create an index.
