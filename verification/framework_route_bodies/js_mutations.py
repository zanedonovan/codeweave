#!/usr/bin/env python3
"""Four chosen production faults, compiled and exercised on real tests. No shared source mutations."""
import argparse,json,subprocess
from pathlib import Path
import mutate
NEG='unknown_or_competing_sources_do_not_become_bound_routes'
FAULTS=[
    ('ordinary-bytes-as-fragment-columns','web','src[pos - bytecol..pos].encode_utf16().count() as u32','bytecol as u32','explicit_syntax_has_original_utf16_and_does_not_assert_runtime'),
    ('accept-lookalike-Nest-package','web/nest','if b.module != "@nestjs/common" {','if false {',NEG),
    ('accept-dynamic-controller-prefix-as-root','web/nest','let p = arg(c.arguments, src)?.trim_matches','let p = arg(c.arguments, src).unwrap_or("").trim_matches',NEG),
    ('overwrite-a-previous-data-router-component','../react_routes','("Component", "identifier" | "member_expression") if component.is_none()','("Component", "identifier" | "member_expression")',NEG),
]
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--target',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
    root=a.root.resolve()
    try:out=mutate.execute(root,a.target.resolve(),'react_routes',FAULTS,5)
    except subprocess.CalledProcessError as e:raise SystemExit(e.stderr.decode()[-1600:])
    out['selector_sha256']=mutate.digest(Path(__file__));a.output.write_text(json.dumps(out,indent=2)+'\n')
    if any(v['state']!='killed' for v in out['mutations']):raise SystemExit(1)
