## Why

A linked Git worktree can have the same commit but different files from its main checkout. A local agent consulting an explicitly selected main-checkout graph needs to know which tree the result describes, without granting remote clients a host filesystem oracle.

## What Changes

Add a read-only local worktree-check and opt-in notices on local stdio reads with two operator-selected paths. Keep archived graph data, existing strict local checkout reads and HTTP authorization unchanged.
