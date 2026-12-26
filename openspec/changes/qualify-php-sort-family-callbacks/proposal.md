## Why

The raw PHP extractor already identifies callback string references in the three standard user-defined sort functions. Actual source-only baseline indexing publishes an anchored callback value for usort but not uasort or uksort despite identical explicit source authority.

## What changes

Reuse the existing PHP comparator signature and exact load, argument and ownership proof for uasort and uksort as well as usort, retaining independent builtin identity and provenance. Do not infer arbitrary arrays, dynamic callback values, named arguments or runtime calls. No PHP compiler or execution is claimed.
