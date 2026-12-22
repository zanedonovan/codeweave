#!/usr/bin/env python3
"""Selected factory attribution and ownership faults; all are isolated test builds."""
from pathlib import Path
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"sidekiq_nix"))
from mutate import main
faults=[
 ("assume-versionless-plain-class-has-apply","scala_factory","proof.needs_scala3 = self.construct(c, inner_args)?;","self.construct(c, inner_args)?; proof.needs_scala3 = false;"),
 ("ignore-local-scala-int-shadow","scala_factory","!self.defs.contains_key(k)","true"),
 ("permit-php-nonstatic-factory","php_factory","factory: static_","factory: true"),
 ("ignore-php-result-self-contract","php_factory",'is_some_and(|k| k.eq_ignore_ascii_case("self"))','is_some()'),
 ("permit-ambiguous-php-class","php_factory","self.definitions.get(k) == Some(&1)","self.definitions.contains_key(k)"),
 ("permit-php-scip-target","php_factory","for ((dir, path), defs) in &self.by_dir {\n            if covered.contains(path.as_str()) {","for ((dir, path), defs) in &self.by_dir {\n            if false && covered.contains(path.as_str()) {"),
]
if __name__=="__main__":main(faults,"scala_php_factory","cg-indexer-scala-php-mutation","Six chosen proof checks for Scala/PHP local static chains; not an exhaustive mutation measure.")
