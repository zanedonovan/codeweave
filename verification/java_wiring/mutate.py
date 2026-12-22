#!/usr/bin/env python3
"""Real named controls against private modified copies. Compilation failures don't count."""
from pathlib import Path
import importlib.util
p=Path(__file__).resolve().parents[1]/"sidekiq_nix/mutate.py"
spec=importlib.util.spec_from_file_location("control",p);control=importlib.util.module_from_spec(spec);spec.loader.exec_module(control)
FAULTS=[
    ("accept-shadowed-local-as-injected-field","java_wiring/java","explicit || !shadows.contains(field)","true"),
    ("ignore-declarations-with-unsupported-imports","java_wiring","if counts.get(&(sc.clone(), fq.to_string())) != Some(&1) {","if false {"),
    ("treat-noncanonical-value-as-relaxed","java_wiring","name == k || c.prefix || java::canonical(k)","true"),
    ("prefer-one-profile-without-evidence","java_wiring","if eligible.next().is_none() && !covered.contains(p.as_str()) {","if !covered.contains(p.as_str()) {"),
    ("allow-annotated-sql-to-silently-coexist-with-xml","java_wiring","if !m.public || !m.abstract_ || m.sql_override {","if !m.public || !m.abstract_ {"),
    ("ignore-scip-on-mapper-target","java_wiring","if !covered.contains(dst.as_str()) {","if true {"),
    ("allow-main-to-bind-test-configuration","java_wiring/scopes","format!(\"{key}\\0{}\", source_set(key, path))","key.to_string()"),
]
if __name__=="__main__":control.main(FAULTS,"java_wiring","cg-indexer-java-wiring-mutation","Seven chosen assertion-level source guards; not all branches or a framework accuracy rate.")
