## Why

An ArkUI state write can identify a declared component build boundary, but that relationship is not an ordinary method invocation or verified rendering. Navigation currently omits this useful static evidence.

## What Changes

- Recognize bounded, clean, direct state declarations and ordinary literal state writes inside one explicitly annotated ArkUI component.
- Publish possible_render_impact rather than calls, preserving exact source provenance and write operation while withholding unsupported/ambiguous state shapes.
- Make normal warm reindexing retract those relations when their source authority changes.

## Impact

Static graph semantics and normal ArkTS indexing. No SDK runtime invocation, render scheduling promise, new protocol feature or general change to call resolution.
