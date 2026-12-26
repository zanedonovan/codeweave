## Why

Published optional descriptor QA workflow received completed zero-job failures (runs 51919990012 and 51919963660). Neither run exercised the descriptor lifecycle. The tracked workflow used runner.temp in job-level env, which GitHub's documented context availability disallows.

## What changes

Resolve the private QA paths only in permitted step-level env/with contexts, including the always-run early refusal and evidence upload. Add a focused workflow context regression.

## Impact

Optional QA workflow validity correction only. Existing producer, namespace, process, release and 94-control rules remain unchanged. Actual hosted qualification remains pending.
