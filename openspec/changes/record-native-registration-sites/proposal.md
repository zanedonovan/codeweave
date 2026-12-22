## Why
Two original fixture files really contain a native export spelling but do not establish which SDK defines it. Keeping the location is useful for source navigation. Relabeling it a registered method or inventing a cross-platform call is not.

## What Changes
- Publish optional, non-callable `native_registration_site` observations for bounded Expo Kotlin and Objective-C macro shapes in a matching package.
- Keep literal spelling, exact name range, syntax family and distinction from a verified registered declaration. Never feed an unverified site to binding or call resolution.
- Report exact cross-file abstentions, including the three existing React Native event cases, separately from enriched controls.

## Capabilities
### Modified Capabilities
- `graph-semantics`: distinguish source-location evidence from registration and executable identity.

## Impact
Local indexer, source navigation, scoped derived-cache epoch, source-truth and independent verification; no SDK, compiler plugins, macro execution or cloud services.
