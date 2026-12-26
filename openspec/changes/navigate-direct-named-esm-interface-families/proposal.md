## Why
The existing local interface-family query reports exact same-file declarations but omits direct cross-file imported interface relations that the native graph already records.

## What changes
Add an explicit opt-in to qualify the narrow direct relative named ESM subset from the same held indexed graph. Keep the existing default, repository/revision grant, graph contents and source-access boundary unchanged. Report admitted cross-file and omitted source counts separately, without compiler, signature or runtime claims.
