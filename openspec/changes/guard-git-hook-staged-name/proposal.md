## Why

Independent review of the local daemon control editor exposed the same deterministic staged-name substitution gap in the previous local Git hook editor. A same-user interleaving can replace the temporary filename after preparation; prior code checks only the destination, then renames/links the substituted inode or deletes its name during error cleanup.

## What changes

Keep the original Git edit staging descriptor alive. Recheck exact staged name, inode, unchanged bounded bytes and file stamp immediately before publishing. Failed cleanup must only unlink the still-owned staged inode. An optional post-link cleanup checks the held identity before deleting the stage link.

## Scope

Only local Git hook staged-file identity and cleanup. No new install destination, authorization, marker, user-hook policy, archive authority, or graph schema. The original .71 evidence remains historical; the fix has an actual deterministic temporary sentinel regression.
