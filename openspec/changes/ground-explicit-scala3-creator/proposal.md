## Why
The unchanged pointed class-construction fixture differs between actual Scala 2.13.16 and Scala 3.3.8. The baseline intentionally declines an unknown dialect. A single explicit sbt Scala 3 release can provide missing evidence without running the build.

## What Changes
Support the existing simple visible local primary-constructor shape for a versioned **root** Scala file. Preserve real case class apply; do not infer a JVM run or support arbitrary sbt syntax. Leave the literal upstream case versionless and red.

## Capabilities
### Modified Capabilities
- `graph-semantics`: explicit, bounded Scala language metadata as a prerequisite for plain-class constructor proxy inference.
## Impact
Local read only. A change to supported metadata invalidates prior inferred edges. No Scala/sbt runtime dependency.
