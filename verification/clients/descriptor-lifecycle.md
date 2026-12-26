# Direct descriptor lifecycle: maintainer verification

This is a standalone QA runner, not a vendor-client activation or release decision. It does not contribute to the existing 94 operational controls or original-body parity.

## Preconditions

Run only on an isolated maintainer-controlled Unix host whose network namespace and inspection capability are already granted by its administrator. Do not change host or workspace security settings to make the check pass. Supply an exact independently verified native archive member or installed executable and its known SHA-256; a local binary that merely has the right version string is not sufficient. The runner requires an ordinary physical executable path, Python 3.11+, local SQLite and a functional local filesystem watcher.

The host wrapper is responsible for process ownership, deadlines, output quotas and isolation. Before launching the verifier or any daemon:

1. Verify the fresh namespace is distinct from the host network namespace, contains only loopback, and has no route to a non-loopback interface.
2. Enable loopback only in that isolated namespace and independently confirm a private local loopback connection works. Confirm the namespace still has no external route.
3. Drop namespace capabilities and prevent privilege gain in the verifier and its descendants. Use a private temporary directory and a bounded owned-process supervisor. Pass no real account, profile, credentials or external endpoint.
4. If any precondition is denied, record the exact refusal and stop; do not run the descriptor/daemon lifecycle without the verified isolation.

When those conditions are confirmed, invoke the existing script within the prepared environment with the verified physical binary and independent digest:

```sh
python3 verification/clients/descriptor_lifecycle.py /absolute/verified/codeweave --expected-sha256 <verified-sha256>
```

Record the archive producer revision/run/attempt and executable hash, runner source hash, namespace observations and the guarded process exit, stdout/stderr and descendant drainage. Require the exact reported checks, not just a successful subprocess exit. A failure remains a failed or blocked lifecycle; a successful run qualifies only the synthetic direct-descriptor contract for that exact executable. Never infer a Codex, Pi or Antigravity model session or a stable Homebrew install from it.

## Current local observations

Five synthetic descriptor custody tests pass. The selected temporary command-equality omission is caught by the unapproved-command refusal test without launching a command; all five tests pass after exact restoration. The actual local environment allowed creation of a distinct network namespace but refused the initial netlink inspection, so the lifecycle stopped before launching Codeweave. No daemon/session, actual generated-descriptor traversal, hosted qualification or measured coverage gain is claimed. The hosted isolated lifecycle remains pending.
