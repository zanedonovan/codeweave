## Why

A foreground local daemon can publish via a single writer lease and serve read-only graph requests, but its owner cannot discover the readiness or request a graceful stop of one explicitly selected daemon without relying on process signals or an external supervisor. The upstream daemon-registry tests use arbitrary caller-provided roots/PIDs; reproducing that authority would permit stopping the wrong process.

## What changes

Add optional, explicit `daemon --control-dir DIR` and local `daemon-status --control-dir DIR` / `daemon-stop --control-dir DIR --run-id ID --yes`. DIR is an already existing canonical same-owner private directory disjoint from the indexed checkout and archive/token files. It is not guessed, globally enumerated or served over HTTP/MCP. A fresh generation is proven by actual held kernel locks and a small ready ticket. A stop request is a generation-specific private local intent, never a signal sent to a record's PID. The daemon acknowledges and stops through its normal graceful lifecycle. Status and wait results distinguish no verified current run, an observed startup/drain transition, ready, requested, draining and confirmed inactive.

## Capabilities

- cli-mcp: explicit owner-only local daemon lifecycle control, with read-only graph transport unchanged.
- quality-parity: pinned original registry source semantics remain separate; live real-process, SQLite and startup-failure controls for the native ownership model.

## Scope

Linux/macOS only; no automatic daemon discovery/start, global daemon registry, PID probing/signaling, shutdown through a graph token or service, installation in an actual user repository, arbitrary removal of control files, or graph schema changes. The independent bounded read queue opt-in is a separate capability; selecting it does not enable owner control.
