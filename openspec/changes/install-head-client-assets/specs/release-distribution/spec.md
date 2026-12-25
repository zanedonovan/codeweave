## ADDED Requirements

### Requirement: Matching inert HEAD client assets

The Homebrew HEAD formula SHALL install a bounded exact reviewable manifest of repository-owned plugin, marketplace, service example and client instruction assets from its staged source revision into its shared data directory, retaining relative paths. It MUST NOT configure any client profile, register plugins, start services or change stable release eligibility.

#### Scenario: Matching asset paths and bytes
- **WHEN** a HEAD candidate is installed and tested on its native runner
- **THEN** the installed asset topology and bytes are verified against the same candidate source and the actual installed plugin manifest is used for the existing binary smoke.

#### Scenario: Invalid manifest or unsafe copy
- **WHEN** asset names are malformed, duplicate, case-fold colliding, noncanonical or a listed source path is missing, hard-linked or linked through a symlink, or the installed tree has unexpected or changed assets
- **THEN** asset installation/verification fails instead of silently substituting other files or activating the plugin.
