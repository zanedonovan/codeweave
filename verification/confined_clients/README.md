# Selected local client authority and package-cache checks

[50 public Unix CLI/rmcp checks](public-observed.json) on Linux executable `de7cd701…`: Codex/Pi/Antigravity preview/create/remove, no sidecar on an absent removal, selected-only writes, real symlink/xattr controls and safe read-only state for both Antigravity configs. Eleven invalid requests and a healthy subsequent query used the actual negotiated stdio endpoint. These are authored product checks, **not** unchanged upstream security-suite or hosted-Brew passes.

[The same 28 original installer cases were rerun](installer-regression.json): original 27 asserted, Codeweave direct 4, explicit preparation 11. One original has no assertions. They are the same [prior cases](../installer_bodies/README.md), **not new parity credit**. No public workflow/real user profile was touched.

[Native Codex package test](codex-observed.json): an actual offline `codex-cli 0.172.0-alpha.2` installed the **synthetic** A from a temporary local marketplace. We checked the versioned directory reported as `installedPath`, SKILL.md marker and results of starting the MCP descriptor **found in that cache**. Editing the marketplace to B left installed A unchanged. Explicit client removal deleted A; reinstallation selected B, proved by its different skill and graph scope, and final removal deleted B. The harness directly exercised the cached stdio command (not a Codex model session). This shows neither automatic plugin refresh nor AGY/Pi/Brew updates. No account or real profiles. Socket creation/connect were denied for Codex; only anonymous socket pairs needed by its local signal handler were allowed. No application update or model request was performed.

```sh
python3 -B verification/confined_clients/public.py /absolute/codeweave out.json
python3 -B verification/installer_bodies/run.py ../upstream /absolute/codeweave raw.json
python3 -B verification/confined_clients/codex_resources.py /absolute/codeweave /absolute/codex codex.json # Linux, libseccomp
cargo test --locked -p spannercg --test lifecycle_boundaries
```
