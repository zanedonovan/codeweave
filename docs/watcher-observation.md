# Watcher observation metadata

The explicit daemon returns an optional MCP result metadata entry named codeweave/watch after a successful indexed read of the repository it watches. The existing text result and tool inventory do not change.

The metadata contains namedPending (a count, or null during full reconciliation), fullReconcilePending, publicationRunning, retryPending, degraded, observationIsNotFreshnessProof, and sample. The sample identifies the post-indexed-read observation; it is not bound causally to the response revision. A zero count is not evidence that the checkout is current. No path or unindexed file body is exposed. Standalone readers and results for other repositories do not receive the observation.
