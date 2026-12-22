#!/usr/bin/env python3
"""C navigation faults in isolated package copies, sharing only compiled dependencies."""
import importlib.util
import sys
from pathlib import Path
sys.dont_write_bytecode=True
path=Path(__file__).resolve().parents[3]/'verification/sidekiq_nix/mutate.py'
spec=importlib.util.spec_from_file_location('controls',path)
runner=importlib.util.module_from_spec(spec);spec.loader.exec_module(runner)
faults=[
    ('literal-slot-is-any-handler','erlang_c_links/c_arrays','Some((name, vec![*item]))','Some((name, slots.dynamic.iter().copied().collect()))'),
    ('writable-table-still-eligible','erlang_c_links/c_arrays','if !declared && !read_call','if false && !declared && !read_call'),
    ('cross-object-field-transfer','erlang_c_links/c_tables','&(obj, key.1.clone())','&(String::from("a"), key.1.clone())'),
    ('macro-receiver-loses-table-identity','erlang_c_links/c_macros','env.table_rows.get(&(var.to_owned(), member.to_owned()))','env.registered.get(&(ty.to_owned(), member.to_owned()))'),
    ('misinterpret-layout-conditional','erlang_c_links/c_macros','!matches!(get(&env.defs, name), Some(Define::Flag))','matches!(get(&env.defs, name), Some(Define::Flag))'),
]
if __name__=='__main__':runner.main(faults,'erlang_c_links','cg-indexer-c-dispatch-mutation','Five selected real mutations on 11+ integration tests; not an overall mutation score.')
