## Why

The existing held C# receiver certificate supports niladic calls only. A plain direct property call with one exact decimal literal of type int can use the same source-bound receiver and declaration evidence without guessing argument types or performing runtime dispatch.

## What changes

- Admit one bounded unsuffixed decimal int literal and require a matching exact plain declared int parameter for both the extension and the ordinary instance branches.
- Preserve niladic links, same-name and namespace precedence, raw references and existing-call precedence. Refuse conversions, ambiguity, incomplete or compiler-owned input and other unsupported argument shapes.

## Impact

Linux source-only heuristic declaration navigation. No assembly, runtime, general overload resolution or unchanged-original raw parity claim. The derivation refreshes existing indexed graphs.
