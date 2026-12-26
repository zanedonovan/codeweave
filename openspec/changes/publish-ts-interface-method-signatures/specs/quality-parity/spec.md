## ADDED Requirements

### Requirement: Indexed TypeScript interface method declarations

Native indexing SHALL retain direct bodyless named ordinary interface method signatures under their exact admitted interface owner, while distinguishing them from executable methods.

#### Scenario: An admitted direct signature in a plain interface
- **WHEN** a TypeScript or TSX source contains a unique supported directly declared named method signature in a plain explicitly exported top-level interface
- **THEN** publish its exact source span, signature and distinct declaration identity with direct containment and declaration-only evidence.

#### Scenario: Unsupported or ambiguous signature
- **WHEN** the declaration uses unsupported names, inheritance, merging, overloads, exceeded name-census bounds or unsupported interface shape
- **THEN** abstain instead of guessing a method identity. Preserve original extraction and reference facts.

#### Scenario: Compiler-owned and ordinary source authority
- **WHEN** an interface method declaration is present in canonical source facts
- **THEN** exclude it from ordinary resolver and compiler overlay inputs. Reattach its validated containment only for a file without SCIP coverage. Preserve ordinary source references, compiler pins and reference owners. Exclude the declaration from executable lexical peer selection, and require full publication for updates outside the selected profile.

#### Scenario: No invocation evidence
- **WHEN** a method declaration exists without independent invocation authority
- **THEN** do not publish invocation or runtime dispatch edges from the declaration.
