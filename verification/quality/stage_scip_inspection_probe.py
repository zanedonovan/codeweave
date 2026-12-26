"""Stage the optional SCIP inspection producer after the mandatory decision, without rewriting it."""
import os
import sys
import subprocess
import json
from pathlib import Path
import scip_inspection_probe as G
import library_probe as L
import whole_body as Q

def stage(out):
    root=Path(os.environ['RUNNER_TEMP']).resolve(strict=True)
    Q.need(out==root/'body-evidence' and out.resolve(strict=True)==out,'unexpected SCIP inspection producer evidence directory')
    # Never reinterpret the existing mandatory raw/semantic decisions.
    before={n:L.held_digest(out/n,L.LOG_LIMIT) for n in ('raw.json','decision.json')}
    try:
        base=L.unique_json(L.read_bytes(out/'provenance.json',L.META_LIMIT))
        probe,log=G.paths()
        first=G.capture(probe,log,base)
        G.stage(out,base,probe,log,first)
        Q.need(before=={n:L.held_digest(out/n,L.LOG_LIMIT) for n in before},'mandatory decision changed')
    except (ValueError,TypeError,KeyError,OSError,RuntimeError,subprocess.SubprocessError) as error:
        (out/G.RECEIPT).unlink(missing_ok=True)
        with (out/G.ERROR).open('x') as stream:json.dump({'error':str(error)},stream);stream.write('\n')
        raise
if __name__=='__main__':
    stage(Path(sys.argv[1]))
