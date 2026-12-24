# Qualify finite Luau prototype receiver evidence
The unchanged #1970 Luau constructed-receiver literal has an ordinary local
table, a niladic setmetatable factory, numeric method and fresh local receiver.
The authenticated Luau compiler, analyzer and VM accept it and return 1, but
the current native closed Lua resolver excludes Luau. Extend only this
source-proven annotation shape, retaining existing Lua behavior and fixed
original receiver denominator. The literal #2115 uses Logger only as a
value, not a declared type, and Luau's analyzer rejects it; do not make a
false typed-parameter edge.
