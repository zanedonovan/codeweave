"""Test tamper handling on a real pinned original checkout and its complete declarations."""
import argparse,copy,json,tempfile
from pathlib import Path
from unittest.mock import patch
import verify as V

def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('upstream',type=Path);up=parser.parse_args().upstream.resolve()
    data=json.loads((V.HERE/'ledger.json').read_text());sites=V.get(up)
    cases={
        'new vendor waiver': lambda r:r['files']['__tests__/spanner-store.test.ts'].update(bucket='provider-operation'),
        'source bytes': lambda r:r['files']['__tests__/spanner-store.test.ts'].update(source_sha256='0'*64),
        'same count, different body identity':lambda r:r['files']['__tests__/setup-wizard.test.ts'].update(decls_sha256='1'*64),
        'unrelated witness with valid line':lambda r:r['files']['__tests__/spanner-store.test.ts']['witnesses'][0].update(decl='some other assertion'),
        'missing original suite':lambda r:r['files'].pop('__tests__/source-provider.test.ts'),
        'fraudulent release claim':lambda r:r.update(release_effect='all passed'),
    }
    with tempfile.TemporaryDirectory() as work,patch.object(V,'get',return_value=sites):
        p=Path(work)/'scope.json';p.write_text(json.dumps(data))
        if V.verify(up,p)['declaration_sites']!=2915:raise ValueError('baseline failed')
        for label,alter in cases.items():
            r=copy.deepcopy(data);alter(r);p.write_text(json.dumps(r))
            try:V.verify(up,p)
            except ValueError:continue
            raise ValueError('accepted tamper: '+label)
    print(f'{len(cases)} corrupted ledgers rejected; real pinned baseline accepted')
if __name__=='__main__':main()
