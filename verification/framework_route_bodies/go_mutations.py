#!/usr/bin/env python3
"""Four scoped, compiled Phase-14 production faults. Do not mix with Phase-13 counts."""
import argparse,json,subprocess
from pathlib import Path
import mutate
P='grounded_http_construction::'
FAULTS=[
 ('byte-positions-for-Go-fragments','go','s[b - p.column..b].encode_utf16().count() as u32','p.column as u32',P+'go_fragments_have_real_utf16_sites_without_claiming_receiver_identity'),
 ('ignore-handler-signature','go/net_http','.filter(|_| signature(n, s, alias))','.filter(|_| true)',P+'net_http_registers_only_compatible_unshadowed_local_declarations'),
 ('accept-wrong-Python-initializer','constructor','if !niladic_class(n, s) {','if false {',P+'python_construction_rejects_rebinding_nested_and_nonordinary_classes'),
 ('inherit-React-through-nonReact-owner','manifest','                break;\n            }\n            if root.is_empty()', '                if ok {break;}\n            }\n            if root.is_empty()',P+'manifest_evidence_requires_owning_package_not_an_alias_and_is_retractable'),
]
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--target',type=Path,required=True);p.add_argument('--output',type=Path,required=True);a=p.parse_args()
    root=a.root.resolve()
    try:out=mutate.execute(root,a.target.resolve(),'web_routes',FAULTS,7,[root/'crates/indexer/tests/grounded_http_construction/mod.rs'])
    except subprocess.CalledProcessError as e:raise SystemExit(e.stderr.decode()[-1600:])
    out['selector_sha256']=mutate.digest(Path(__file__));a.output.write_text(json.dumps(out,indent=2)+'\n')
    if any(v['state']!='killed' for v in out['mutations']):raise SystemExit(1)
