#!/usr/bin/env python3
"""Four chosen first-party compiled faults; the production workspace is untouched."""
import argparse,json,subprocess
from pathlib import Path
import mutate
cases='rest_evidence::'
FAULTS=[
 ('count-group-instead-of-Go-formal-names','../gin/syntax',' && names(rest[0]) <= 1','', 'two_grouped_string_names_do_not_make_a_gin_verb'),
 ('allow-source-Spring-counterfeit','rest/spring','if package == WEB {','if false {',cases+'one_real_mapping_and_no_guessed_routes_on_competing_evidence'),
 ('accept-unknown-controller-annotation','rest/spring','                _ => return,','                _ => (),',cases+'one_real_mapping_and_no_guessed_routes_on_competing_evidence'),
 ('project-byte-positions-as-UTF16','rest','src[off - p.column..off].encode_utf16().count() as u32','p.column as u32',cases+'coords_refer_to_original_text_not_wrapper_and_dynamic_is_not_a_literal'),
]
if __name__=='__main__':
    a=argparse.ArgumentParser(description=__doc__);a.add_argument('--root',type=Path,required=True);a.add_argument('--target',type=Path,required=True);a.add_argument('--output',type=Path,required=True);v=a.parse_args();root=v.root.resolve()
    try:out=mutate.execute(root,v.target.resolve(),'gin_chain',FAULTS,8,[root/'crates/indexer/tests/rest_evidence/mod.rs',*sorted((root/'crates/indexer/tests/gin_fixture').glob('*'))])
    except subprocess.CalledProcessError as e:raise SystemExit(e.stderr.decode()[-1500:])
    out['selector_sha256']=mutate.digest(Path(__file__));v.output.write_text(json.dumps(out,indent=2)+'\n')
    if any(x['state']!='killed'for x in out['mutations']):raise SystemExit(1)
