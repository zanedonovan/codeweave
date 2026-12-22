# Agent evaluation policy

## Purpose
Separate the future study of coding-agent token use and task quality from the current work of proving the correctness of the code graph.

## Requirements

### Requirement: Defer token and cost benchmarking until parity
A new token-efficiency evaluation MUST NOT be started or represented as a product benefit until the source-grounded parity and required quality gates have actually passed and the follow-on evaluation has been explicitly scoped.

#### Scenario: Candidate saves output bytes but parity is open
- **WHEN** a bounded graph answer is shorter but semantic or quality gates remain red
- **THEN** report its measured bytes only; do not infer savings in tokens, tool calls, task success or cost.

#### Scenario: Eligible subsequent study
- **WHEN** a separate post-parity study is approved
- **THEN** it defines fixed workloads, baselines, candidate revisions, task-quality criteria and provider-measured usage before collecting results.
