## Why

Existing installer, static plugin transport and daemon checks exercise separate contracts; they do not launch the exact newly installed direct descriptor and observe an actual daemon publication through an existing client session.

## What changes

Add a standalone verification-only lifecycle runner for Codex TOML, Pi JSON and Antigravity JSON direct descriptors, plus local transport and descriptor authority controls. It uses only an independently pinned Codeweave executable, synthetic private profiles, one disposable daemon and one deliberately different ambient graph.

## Impact

No product behavior, native vendor client, model session, user profile, 94-control gate or release qualification changes. The standalone runner can be applied to an exact installed/verified artifact before considering a hosted installation gate.
