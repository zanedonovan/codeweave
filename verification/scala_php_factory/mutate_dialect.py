#!/usr/bin/env python3
"""Real named tests detect bypassed version/scope checks; no changes to shared source."""
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"sidekiq_nix"))
from mutate import main
faults=[
 ("allow-scala2-as-dialect-evidence","scala_factory/dialect",'parts.next() != Some("3")','!matches!(parts.next(), Some("2"|"3"))'),
 ("ignore-competing-build-definitions","scala_factory/dialect",'n != "build.sbt"','false && n != "build.sbt"'),
]
if __name__=="__main__":main(faults,"scala_build_setting","cg-indexer-explicit-scala-version-mutation","Two chosen version-source guards; not a compiler or general sbt interpreter.")
