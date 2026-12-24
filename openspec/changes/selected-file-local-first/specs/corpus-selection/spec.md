## ADDED Requirements

### Requirement: Certify file-local selected source without widening checkout scope
The native indexer SHALL admit selected-only first publication through a versioned per-language file-local source-fact certifier, initially for actual YAML/Twig/properties facts satisfying the native extractor contract. It MUST NOT assume a valid file-local graph, full syntax validity or completeness from extension or from the absence of an import alone.

#### Scenario: Real file-level facts with no graph nodes
- **WHEN** the actual native certifier observes a bounded selected file whose native facts correctly contain zero nodes or only attributable file-local structural configuration keys
- **THEN** the real file record is indexed with its actual canonical name, language and source digest, and only the actual safe local graph facts are committed
- **AND** no phantom node, cross-file edge, source retention, configuration value, raw diagnostic text, skipped-success placeholder or external dependency is invented.

#### Scenario: Case-insensitive entry alias or unsupported detector alias
- **WHEN** actual selected name/ancestor spelling fails certification or a case-equivalent requested spelling would bypass an excluded directory, two distinct selected or ancestor names designate the same inode, or an unsupported suffix maps to a supported language only through an unrelated detector alias
- **THEN** the selected attempt refuses before reading the suspect body or publishing any facts, without unselected directory enumeration to find an alternative spelling
- **AND** exact repeated use of the same certified canonical ancestor remains admissible; platform/volume entry spelling not actually certified is unavailable rather than represented as covered.

#### Scenario: Selected path or sampled checkout changes
- **WHEN** any selected path or ancestor is excluded, linked, nonregular, over budget, malformed, affected by unsupported policy, or observed to change inode/type/ctime/mtime/size/link state or actual bounded source hash before the publication fence
- **THEN** the entire selected attempt refuses and previously published facts remain unchanged rather than using a replaced checkout or reading another file
- **AND** results do not claim filesystem-wide atomicity or source freshness beyond the last validated sample.

### Requirement: Exact supported detector pair before body read
The certifier MUST require an explicit supported suffix-to-actual-native-detector pair (`.yaml`/`.yml` ↔ `yaml`, `.twig` ↔ `twig`, `.properties` ↔ `properties` in the initial lowercase-suffix profile) before reading a selected source body; unrelated detector aliases such as Play `conf/routes` or `.routes` MUST NOT enter this profile.

#### Scenario: Unsupported or ambiguous language
- **WHEN** suffix and native detector do not match one of these explicit pairs
- **THEN** refuse rather than read the selected body or publish its facts.

### Requirement: Exact source-backed initial facts
Initial facts SHALL contain no references, edges or diagnostics and either zero nodes or only actual YAML/properties structural key constants with exact singleton `configKeyOrigin=structural-v1` metadata, signature equal to the qualified key, no docstring/SCIP and attributable key identity/source range. Additional future metadata/facts MUST NOT be silently admitted.

#### Scenario: File-local facts outside initial profile
- **WHEN** native extraction yields other facts, metadata or diagnostics
- **THEN** refuse rather than dropping or reclassifying facts to fit the selected-only profile.

### Requirement: Bounded held checkout path acquisition
Acquisition SHALL use canonical explicit selected relative paths from the already-held checkout, existing hard-exclusion/root rules, bounded file/name/depth/aggregate-source/graph-proof budgets, and strict nofollow regular single-link file and ancestor identity checks.

#### Scenario: Unsupported or ambiguous selection policy or source
- **WHEN** unsupported or ambiguous ignore/config/manifest/nested-repository policy or any selected path with unsafe, missing, unreadable, binary, oversized, malformed or nonlocal unsupported extraction facts is encountered
- **THEN** refuse before publication; no unselected directory enumeration or source body read is authorized.

### Requirement: Certify actual selected entry spelling and inode ownership
Actual entry spelling SHALL be certified from held and visible objects without unselected directory enumeration, not inferred from the requested spelling alone; reject case-equivalent aliases to excluded dirs and distinct selected/ancestor names with identical `(dev,ino)`. If the platform/volume cannot certify actual spelling under these constraints, refuse rather than guess.

#### Scenario: Actual identity cannot be established
- **WHEN** a selected actual spelling or distinct selected/ancestor identity cannot be proved under the bounded held-path profile
- **THEN** refuse without broadened authority or unselected directory enumeration.

### Requirement: Initial bounded syntax and actual-name support
The first profile SHALL require valid bounded whole YAML parser syntax without unsupported aliases, tags or directives; conservative plain single-line properties keys and values; and literal Twig tracking text or simple balanced identifier interpolations only. Linux name proof MUST be confined to certified case-sensitive filesystem directories with actual held object spelling; unsupported filesystems and unverified other hosts refuse.

#### Scenario: Native tracking adapter has incomplete syntax knowledge
- **WHEN** a selected input contains malformed YAML, unsupported YAML anchors/aliases/tags/directives, unsupported properties continuation/escape/key or unbalanced/unsupported Twig syntax, or a host/filesystem cannot prove actual name spelling
- **THEN** refuse rather than infer syntax or path authority from empty native facts, and keep ordinary/full indexing semantics unchanged.
