## Why

A hosted reference QA run returned a raw mismatch under Actions' Bash errexit mode before persisting its exit record. The missing record prevents independent source-truth replay.

## What Changes

Preserve the genuine raw process exit and log, including a nonzero outcome, under the actual hosted shell. Keep the independent raw recheck and every required candidate gate unchanged.
