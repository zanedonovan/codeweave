#!/usr/bin/env python3
"""Isolated faults in the mobile bridge; no claim to exhaustive mutation coverage."""
from pathlib import Path
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sidekiq_nix"))
from mutate import main

FAULTS = [
    ('sdk-import-name-only', 'native_mobile/js', 'b.module == lib && b.name == symbol', 'b.name == symbol'),
    ('js-shadow-ignored', 'native_mobile/js', 'counts.get(name).copied().unwrap_or(0) == n', 'counts.get(name).copied().unwrap_or(0) >= n'),
    ('native-module-ambiguity-ignored', 'native_mobile', 'v.len() != 1', 'v.is_empty()'),
    ('objective-c-header-unchecked', 'native_mobile/legacy', 'if !sdk {', 'if false && !sdk {'),
    ('platform-alternative-becomes-call', 'native_mobile', '"platform_alternative",', '"calls",'),
    ('compiler-owned-native-definition-published', 'native_mobile', '|| covered.contains(*path)', '|| (false && covered.contains(*path))'),
    ('expo-property-collision-ignored', 'native_mobile/expo', 'other.name == r.name && other.kind != "Name"', 'other.name == r.name && other.kind == r.kind'),
    ('unmapped-fabric-provider-selected', 'native_mobile', 'views.get(&(&cx.root, class)).map(Vec::as_slice)', 'views.values().next().map(Vec::as_slice)'),
]
if __name__ == "__main__":
    main(FAULTS, "native_mobile", "cg-indexer-native-mobile-mutants",
         "Eight targeted mobile framework identity, authority, and relation faults; not exhaustive.")
