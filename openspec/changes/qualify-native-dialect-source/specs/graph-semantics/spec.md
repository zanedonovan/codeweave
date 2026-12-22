## ADDED Requirements
### Requirement: Extract shader dialect facts without guessing C++ behavior
The extractor SHALL distinguish isolated source transformations from full native parse-and-extract. It MUST NOT assert runtime GPU execution or infer a global callable binding merely from a matching name.
#### Scenario: An actual Metal shader entry is declared
- **WHEN** bounded, literal Metal entry-point and attribute syntax occurs in a Metal source unit
- **THEN** the extractor may index the declaration and its source-written call sites at the original locations without treating decorated fields as base classes.
#### Scenario: A CUDA launch is syntactically bounded
- **WHEN** a recognized launch has a callable-shaped left operand, a bounded balanced configuration, and following argument list
- **THEN** the SDK may mask only the configuration span, leaving instruction text, subsequent tokens and line layout intact.
#### Scenario: Dialect lookalikes or missing declarations
- **WHEN** syntax is in a literal, comment, directive or ordinary unrelated source or is malformed or unbound
- **THEN** the scoped rule MUST abstain rather than manufacture a normalization, binding or dispatch. A helper result is not proof of a complete parse or type check.
#### Scenario: An unconditional quoted header has a same-directory source file
- **WHEN** a C/C++ translation unit directly includes a literal sibling header and a different directory contains a namesake
- **THEN** the local header's source dependency SHALL NOT be assigned to the namesake; angle includes, macro/conditional forms and absent local files MUST NOT acquire a speculative search-path target.
