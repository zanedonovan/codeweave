"""Exact prior source-local malformed XML facts used by the native regression."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

PREFIX="<mapper namespace='demo.Ops'><sql id='cols'>c</sql><select id='get'><include refid='cols'/>"
TAILS=[
 (" <bad <></select>",True),
 (" x &unknown;</select>",True),
 (" <!-- bad -- comment --></select>",True),
 (" x</select id='get'>",True),
 (" <![CDATA[not closed</select>",False),
 (" x</select><?late?>",True),
 (" x</select><select id='other' id='duplicate'/>",True),
]
OLD='0dec312ff64f54d81cceed67e74ff435f9d57c390b7ed1aefac5062339fb92fd'
def digest(path):
    with open(path,'rb')as f:return hashlib.file_digest(f,'sha256').hexdigest()
def measure(probe):
    assert digest(probe)==OLD
    rows=[]
    for tail,has in TAILS:
        src=PREFIX+tail+'</mapper>'
        raw=json.loads(subprocess.check_output([probe],input=json.dumps(
            dict(op='extract',path='a.xml',source=src,language='xml')).encode(),
            env={**os.environ,'LLVM_PROFILE_FILE':os.devnull},timeout=20))['facts']
        nodes=[(n['name'],n['kind'])for n in raw['nodes']]
        refs=[(r['referenceName'],r['referenceKind'],r['line'],r['column']) for r in raw['references']]
        assert (('get','method')in nodes)==has
        assert refs==([('demo.Ops::cols','references',1,68)] if has else [])
        rows.append(dict(source_sha256=hashlib.sha256(src.encode()).hexdigest(),nodes=nodes,references=refs))
    assert digest(probe)==OLD
    return dict(product='e2cf557dcf2d0150566a8be2619dbb8f55f529e0',probe_sha256=OLD,driver_sha256=digest(__file__),
        rows=rows,scope='Actual prior Rust raw extraction behavior (not a new upstream comparison); unclosed CDATA prevents the enclosing statement from emitting its references.')
if __name__=='__main__':
    probe,out=map(lambda p:Path(p).resolve(),sys.argv[1:])
    report=measure(probe);out.write_text(json.dumps(report,indent=2)+'\n');print(len(report['rows']))
