## Why
A valid C# property receiver and explicitly imported extension method currently have separate indexed declarations and a raw call but no typed navigation relation. The compiler-valid authored old fixture demonstrates the missing source declaration evidence; its adjacent ordinary property call remains a separate gap.

## What Changes
- Add bounded direct typed parameter property-to-extension declaration navigation in a held Linux project-marker scope.
- Preserve raw extraction, ordinary nominal receiver and compiler-overlay behavior.
- Refuse ambiguous, omitted or unsupported source rather than guessing.
