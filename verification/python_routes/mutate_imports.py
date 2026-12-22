#!/usr/bin/env python3
"""Check that distinct Python import symbols and ambiguity controls reject semantic faults."""
import importlib.util
from pathlib import Path

helper = Path(__file__).resolve().parents[1] / "sidekiq_nix/mutate.py"
spec = importlib.util.spec_from_file_location("controls", helper)
controls = importlib.util.module_from_spec(spec)
spec.loader.exec_module(controls)
FAULTS = [
    ("from-import-collapses-member-at-same-line", "resolution",
     "(r.line, r.column) == (n.start_line, n.start_column)", "r.line == n.start_line"),
    ("module-import-picks-first-ambiguous-path", "resolution",
     'unique(candidates).map(|id| (id, "python-import-file"))',
     'candidates.into_iter().next().map(|id| (id, "python-import-file"))'),
]
if __name__ == "__main__":
    controls.main(FAULTS, "semantic_parity", "cg-indexer-py-import-mutation",
                  "Two targeted Python dependency identity faults; not exhaustive.")
