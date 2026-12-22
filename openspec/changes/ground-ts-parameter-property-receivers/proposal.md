## Why

The upstream same-name fixture has four grounded source calls via imported types of readonly constructor parameter-properties. Current indexing can find type references but not the method-to-method graph edge; a grouped display cannot reconstruct missing evidence.

## What Changes

Record statically declared TS receivers for a narrowly supported this.field.method() call when an explicit named relative import, single owner property and unique public target method are all proven. Do not equate this with a runtime dispatch guarantee.

## Capabilities

- Modified: graph-semantics

## Impact

A new native indexer semantic rule operating only on trusted indexed source facts, with read-only compiler witnesses and public navigation controls.
