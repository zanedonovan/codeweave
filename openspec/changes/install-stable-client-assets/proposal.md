## Why

New native archives carry matching inert client and service assets, but stable formula generation is deliberately blocked until the stable installation path can preserve those files.

## What Changes

- Generate stable formulas only from the already fully verified matching release archives, pinning their exact source asset names.
- Install those files and the existing binary alias/notices in the same inert shared-data topology as HEAD; keep HEAD's source build and stable's binary-only dependency behavior.
- Require same-source installed asset bytes and exact notice paths in the existing stable native matrix before the existing tap promotion.

No release, tag, client profile, service activation or new promotion authorization is created by this change.
