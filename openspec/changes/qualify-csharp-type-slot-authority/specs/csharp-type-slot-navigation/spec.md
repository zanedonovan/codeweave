## ADDED Requirements

### Requirement: Explicit nominal source qualification
For supported C# type slots, the indexer MUST resolve an explicit ordinary dotted namespace path or distinct compilation-unit type alias only to one verified accessible top-level public non-generic declaration in the admitted source scope. Unknown lexical namespace roots, type shadows, aliases, competing declarations or compiler ownership MUST withhold heuristic references.

#### Scenario: Complete participating scope
- **WHEN** a relevant admitted C# source contains a global or conditional using, or known omitted/unadmitted C# paths or ambiguous admission/scope metadata could participate in lookup
- **THEN** the new source certificate is withheld for that dependent scope; ignored or unadmitted source bodies are not opened to resolve uncertainty

#### Scenario: Explicit qualified return
- **WHEN** a clean ordinary method return slot contains `Other.Box` and the complete admitted scope uniquely declares that public class without ambiguity
- **THEN** its source reference identifies that declaration, not a same-name class in the method's own namespace (including a decoy in another file)

#### Scenario: Local type alias
- **WHEN** a compilation-unit `using Alias=Other.Box;` and a direct alias-use type slot are proven in the same source scope
- **THEN** the reference targets the actual `Other.Box` declaration at the alias-use site

#### Scenario: Competing qualification or compiler authority
- **WHEN** any needed source scope, leading namespace/type identity, unique public target or source ownership is unproven or compiler-covered
- **THEN** no new heuristic type-slot reference is published and generic name fallback cannot undo the veto

### Requirement: Exact raw and published coordinates
The indexer MUST preserve existing raw extraction facts and derive a unique published `references` occurrence from the exact raw source owner, ordinal, kind, span and actual terminal or alias UTF-16 token position. This evidence MUST NOT imply runtime classpath, construction or direct call authority.

#### Scenario: Qualified raw anchor differs from terminal
- **WHEN** the raw extractor records `Box` at the complete `Other.Box` span's start
- **THEN** the published edge uses the actual terminal `Box` token position while the original raw observation is unchanged

#### Scenario: No automatic call semantics
- **WHEN** a qualified or aliased type-slot reference is published
- **THEN** its provenance is heuristic source navigation with `runtimeVerified` and `classpathVerified` false, and no direct-call or runtime-flow certificate is produced

### Requirement: Revision-bound scope retraction
A qualified source reference MUST be rederived only with its complete source-scope authority. Full warm publication MUST retract or retarget obsolete edges on an alias, declaration, scope or coverage change and MUST agree with a fresh index. Existing selective and repair authority MUST NOT be broadened.

#### Scenario: Retarget, make ambiguous, restore
- **WHEN** an alias destination changes, a competing scope appears and then the original unambiguous source is restored
- **THEN** each published result matches a fresh index, an unchanged repeat is a no-op, and the previously pinned reader remains on its original revision
