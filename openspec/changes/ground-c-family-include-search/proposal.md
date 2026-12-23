## Why

A caller that includes "sub/file.h" or whose translation unit explicitly searches a repository directory currently loses a real file dependency. Guessing a header from its basename can also give an agent the wrong definition.

## What Changes

Use ordinary literal includes, exact checkout-relative paths and a bounded root compilation database to record the first supported project header for each translation unit. Expose read-only inspection of the same search rules. Keep unproven and system headers unresolved. Recheck the complete thirteen-case upstream include group, distinguishing predicate, source, filesystem and graph observations.
