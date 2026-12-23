## ADDED Requirements

### Requirement: Local census and runtime-directory hygiene
Codeweave SHALL distinguish actual admission from an explicitly requested bounded exclusion preview. Its scanner, scope probe and watcher SHALL consistently exclude the three exact conventional runtime directories. Filename-generated classification SHALL inform reporting and ranking only.

#### Scenario: An archive directory resembles application code
- **WHEN** a checkout contains sources under .spannercg-win, .spannercg-wsl, and a user-defined .spannercg-notes directory
- **THEN** the conventional runtime directory sources cannot enter the published corpus, while otherwise admissible notes sources remain discoverable, and explicit archive selection is unchanged.

#### Scenario: Testing an exclusion without applying it
- **WHEN** an operator requests a census preview with hypothetical additional exclusions
- **THEN** the result distinguishes real admitted files from projected totals, never mutates the selected directory or graph, and refuses over-budget inputs rather than presenting a partial exact count.

#### Scenario: Generated and hand-authored declarations share a name
- **WHEN** a recognized generated basename and ordinary implementation both declare the requested symbol
- **THEN** generated declarations remain queryable and the filename hint applies consistently to census and graph search without asserting generator provenance.

#### Scenario: Paired corpus workflows
- **WHEN** the pinned corpus, generation, extension, watch-scope and state-path use cases are qualified
- **THEN** every selected source-backed outcome and actual native response is recorded, including deliberate literal or backend differences; separate operational controls cannot supply raw parity credit.
