## Why
Explicit CFML application mapping declarations are source evidence for component-path navigation, but the current exact local resolver has no mapping model. In an authored root application fixture, three natural raw references to the declared mapped component exist while no corresponding public navigation reaches it.

## What changes
Admit one narrow literal root Application.cfc mapping, share existing typed component target eligibility for direct mapped extends and exact declared-parameter receiver navigation, and refuse ambiguous or unavailable scope. Preserve the existing ordinary resolver and raw extraction. The new Linux-only source profile does not execute CFML or certify runtime mapping, administrator configuration, DI, mapped implements, tag callable arity or unchanged-original parity.
