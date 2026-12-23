## Why

ArkTS source extraction already passes the selected raw declaration contract, but two real OHPM workspace projects have declared local packages and exported receiver methods which the published graph does not reach. Some other ArkUI original cases assume runtime event or page/state behavior not established by their source.

## What Changes

Resolve only explicitly declared checkout-local OHPM file dependencies through their own nearest manifest and declared main entry. Use actual import/re-export scopes and nominal source-owned receiver declarations, preserving same-name decoys and compiler boundaries. Assess ArkUI event/state/route cases using static source identity and actual registration evidence, not presumed execution.
