# Recall a Dart inherited method across an explicit sibling import

The pinned original resolves a written static factory-result call to a member on the result's superclass in a separate Dart source file. The original same-file fixture already passes; separating `Base` into a literal `base.dart` import leaves the native path unlinked. Extend only the certified local nominal chain with one exact admitted ordinary sibling import, using static declarations rather than a global name match.
