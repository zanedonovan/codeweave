#!/usr/bin/env python3
"""Target authenticated Go service identity and negative controls; compiler errors do not count."""
import sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"sidekiq_nix"))
from mutate import main

if __name__=="__main__":
    base="grpc_registration"
    main([
        ("incorrectly-expose-as-call",base,'kind:"registered_implementation".into()','kind:"calls".into()'),
        ("drop-registration-site-compiler-precedence",base,' || covered.contains(*reg_path)',''),
        ("accept-mutated-or-escaped-service-descriptor",base,'if escaped {','if escaped && false {'),
        ("first-registration-wins-in-ambiguous-project",base,'let [(reg_path, reg_pkg, site)] = choices.as_slice() else','let Some((reg_path, reg_pkg, site)) = choices.first() else'),
        ("different-parameter-message-types-accepted",base,'|| req.name != rpc.request',''),
        ("ignore-registrar-body",base+"/generated",'if tokens(reg, s) != word_tokens(&setup) {','if !tokens(reg, s).iter().any(|t| t == "RegisterService") {'),
        ("accept-mocked-service-handler-body",base+"/generated",'if tokens(fun, s) != word_tokens(&expected) {','if false && tokens(fun, s) != word_tokens(&expected) {'),
        ("accept-replaced-go-module",base+"/scope",'!replaced && grpc == 1','grpc == 1'),
    ],"grpc_registration","cg-indexer-grpc-registration-mutant","Eight hand-selected compiled Go registration source faults only; not exhaustive mutation or code coverage.")
