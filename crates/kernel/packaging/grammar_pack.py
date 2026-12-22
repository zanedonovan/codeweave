#!/usr/bin/env python3
"""Round-trip upstream parser.c without a runtime download. Dev utility only."""
import argparse, base64, gzip, hashlib, io, pathlib
GRAMMARS = tuple(row.split('\t',1)[0] for row in (pathlib.Path(__file__).resolve().parents[1]/'packaging'/'GRAMMARS.tsv').read_text().splitlines())
ROOT=pathlib.Path(__file__).resolve().parents[1]
def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('action',choices=['pack','unpack','verify'])
    parser.add_argument('--raw-dir',type=pathlib.Path,help='directory containing <grammar>/parser.c')
    args=parser.parse_args()
    if args.action!='verify' and args.raw_dir is None: parser.error('--raw-dir required')
    rows=[]
    for grammar in GRAMMARS:
        assets=ROOT/'third_party'/'grammars'/grammar/'packed'
        if args.action=='pack':
            raw=(args.raw_dir/grammar/'parser.c').read_bytes()
            mem=io.BytesIO()
            with gzip.GzipFile(filename='',mode='wb',fileobj=mem,compresslevel=9,mtime=0) as f:f.write(raw)
            packed=mem.getvalue()
            assets.mkdir(exist_ok=True)
            parts=[packed[i:i+65536] for i in range(0,len(packed),65536)]
            for idx,part in enumerate(parts):
                (assets/f'{idx:03}.gz.b64').write_bytes(base64.b64encode(part)+b'\n')
            for stale in sorted(assets.glob('*.gz.b64'))[len(parts):]: stale.unlink()
            rows.append(f'{grammar}\t{len(raw)}\t{hashlib.sha256(raw).hexdigest()}\t{len(parts)}')
        else:
            row=next(l for l in (ROOT/'packaging'/'GRAMMARS.tsv').read_text().splitlines() if l.startswith(grammar+'\t'))
            _,length,expected,count=row.split('\t')
            files=sorted(assets.glob('*.gz.b64'))
            if len(files)!=int(count):raise SystemExit(f'{grammar}: wrong number of chunks')
            raw=gzip.decompress(b''.join(base64.b64decode(f.read_bytes().strip(),validate=True) for f in files))
            if len(raw)!=int(length) or hashlib.sha256(raw).hexdigest()!=expected:raise SystemExit(f'{grammar}: digest/length mismatch')
            if args.raw_dir and args.action=='verify':
                if raw!=(args.raw_dir/grammar/'parser.c').read_bytes():raise SystemExit(f'{grammar}: differs from checkout')
            if args.action=='unpack':
                out=args.raw_dir/grammar/'parser.c';out.parent.mkdir(exist_ok=True,parents=True)
                if out.exists():raise SystemExit(f'{out} already exists')
                out.write_bytes(raw)
            print(grammar,expected,len(raw),'OK')
    if rows:(ROOT/'packaging'/'GRAMMARS.tsv').write_text('\n'.join(rows)+'\n')
if __name__=='__main__':main()
