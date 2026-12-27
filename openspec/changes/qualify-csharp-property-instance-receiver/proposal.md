## Why
The existing held C# property receiver profile can navigate an explicit extension declaration, but the adjacent valid ordinary instance property call still lacks its declared target. The previously verified compiler-only fixture supplies both exact raw observations and independent ordinary local control.

## What Changes
- Reuse the same held typed parameter/property receiver evidence to qualify direct ordinary instance method declarations.
- Preserve the existing extension relation and ordinary call precedence.
- Refuse ambiguous, unsupported, omitted or compiler-owned evidence; no runtime or classpath claims.
