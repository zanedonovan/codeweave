## Why
Two existing receiver fixtures define different inline methods of the same name in different translation units. Lexical navigation must not pick the first indexed method.
## What Changes
Use a narrow same-source proof for direct local-object and type-qualified inline public calls; verified per translation unit, not as linked-program behavior.
## Impact
No compiler launched by the index; authentic independent C++ compilation is validation only.
