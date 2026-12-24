# Design
Use the existing conventional source-set scope and full candidate declaration
census, not global class names. An actual typealias target must be an
ordinary uniquely anchored, accessible top-level class declaration inside the
same indexed platform source set and project root. Initially accept an
unqualified exact same-package target or an explicit source-qualified/imported
target with no competing binding; no external dependency, alias chain,
generic, inheritance, unsupported constructor/profile or ambiguous class
selection. The expect/alias name and nominal role must match the common
source set. Require compatible and unique actual source member signatures
with conservative exact supported types and parameter identities. Any
unsupported alias or member stays opaque. Candidate declaration relations
are references, not calls: common expect → actual alias and alias → exact
local provider. These permit impact navigation without claiming a Gradle
target or executed implementation. Compiler authority supersedes every
affected endpoint; changed definitions and competing candidates retract
on full sync, and source-free warm/fresh snapshots agree.

Use an actual authenticated Kotlin JVM compiler over inert common/actual
source fixtures and inspect compiled method linkage; include compiler-rejected
incompatible, private and ambiguous controls. The original #5272 calls an
external ReentrantLock an actualizer for an incompatible acquire member;
do not infer the missing classpath or fix its raw outcome by guessing.
Only measured prior cohort comparisons and authored controls are counted.
