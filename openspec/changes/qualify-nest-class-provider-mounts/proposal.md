## Why

Ordinary Nest modules frequently include a direct class-provider list and export some of those providers. The existing bounded RouterModule source resolver rejects these entire module declarations and loses otherwise proven mount hints, including when the root App module has its own class provider.

## What changes

Recognize only bounded literal direct class-provider and exported-provider subset declarations under the existing pinned Nest 11.1.3, source-owned direct class and package identity proof. Preserve route identities, handler references, raw extraction and the non-runtime mount meaning. Refuse unresolved, competing, foreign, compiler-owned, sparse, dynamic or custom-provider inputs.

## Impact

A source-navigation product extension, not runtime dependency injection or renamed routes. Derived graph revision changes so existing indexed repositories recompute the new evidence. No unchanged original source raw gain or release qualification.
