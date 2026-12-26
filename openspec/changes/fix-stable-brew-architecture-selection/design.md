## Decision

Homebrew 7.0.17 and 7.0.21 were observed in the failed packaged installs. Their pinned `ArchRequirement` implementation consumes the first architecture tag and checks one architecture, so the former array is not a disjunction. Declare one scalar architecture inside the matching `on_arm` or `on_intel` block in each operating-system branch: ARM64 or x86_64 respectively. Keep the URL/checksum adjacent and tied to the same verified archive. The existing per-target archive verifier and localized-formula reverse equality are unchanged.

Primary implementation references:
- https://github.com/Homebrew/brew/blob/f0d978b35cf8803c7f3ac877e051949767470cd1/Library/Homebrew/requirements/arch_requirement.rb
- https://github.com/Homebrew/brew/blob/013bf00d550d9645bbbb3bc62071157d5069ec9f/Library/Homebrew/requirements/arch_requirement.rb

## Verification

A focused generated-formula test uses all four real synthetic archive fixtures and checks exact ordered branch blocks, scalar requirements and the matching verified URL/checksum; the prior global array must fail this test. Re-run the existing packaging tests, formula hook checks and strict OpenSpec. Only a fresh exact same-attempt native archive and real standard Brew install/test on each host qualifies corrected distribution. Do not waive Intel Homebrew platform warnings or infer x86 installation success from ARM results.
