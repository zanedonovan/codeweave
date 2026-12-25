## Context

The pinned Java kernel emits function_ref observations with an exact owner and UTF-16 terminal member coordinate. Existing callbacks resolve same-package/lexical values, deliberately rejecting cross-package name guesses. The Java source-wiring bridge already has captured Java CSTs and Maven/Gradle marker boundaries; reuse these proofs, not filesystem or compiler execution.

## Decisions

1. Bounded normal admitted snapshot and clean ordinary directly declared Java class with explicit package/path agreement under src/main/java. Require both parties in the same lexical project root and main source set; existing verified marker scope must match exactly, with unmarked fallback only at a conventional checkout root. Do not evaluate build files or infer classpath.
2. Count unique admitted top-level FQNs from the Java CST, including records and annotation declarations absent from ordinary extraction, and case-folded file paths. Refuse the new certificate on unproved malformed/diagnostic-rejected visible Java or literal Unicode-escape spellings that can change pre-lexical interpretation. Require exact single nonwildcard ordinary imported provider binding across packages, public ordinary provider class, unique direct owned public static method and exact callable primitive signature. Opposing imports, duplicate FQN, same-package qualifier/SAM, source-declared JDK SAM, nested/type-param/lambda scopes, ambiguous overloads, and unsupported/covered participants withhold.
3. Only direct single statements in ordinary niladic void methods: a unique ordinary static method parameter typed by the explicit java.util.function.IntConsumer import and one exact Type::member argument to that method, or an exact direct local Runnable variable declaration using implicit java.lang or an exact explicit import. Require target static void(int) or static void() respectively; no boxing, conversion, inheritance or inferred callback execution.
4. Match the exact raw function_ref, owner and terminal member coordinate with empty candidate set and no authoritative symbol. Publish references with the existing fnRef/refKey identity contract, basis java-imported-static-callback, runtimeVerified false and classpathVerified false. Gate only the new certificate on the existing valueReferences policy and environment switch. Existing callback handling and calls remain unchanged, and raw archival facts are preserved.
5. Advance native derivation .83 to .84. Prove normal warm/fresh/no-op, rebind, disappearance, project-boundary and covered-source controls. Authored Java fixtures are independently compile-checked, not executed; no original raw comparison score claim.

## Validation

Use exact accepted old baseline source bytes including same-short-name other-package decoy and Maven marker. Compare actual raw callback identities and static edges on old/new, targeted native tests and a meaningful uniqueness/authority mutant.
