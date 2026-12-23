"""A read-only upgraded client must not rewrite postings in an unchanged old archive."""
import hashlib,json,os,sqlite3,subprocess,sys,tempfile
from pathlib import Path
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def run(old,new,out):
    tests={};info={}
    with tempfile.TemporaryDirectory() as name:
        w=Path(name);root=w/'src';root.mkdir();src=root/'enc.ts';db=w/'index.db'
        src.write_text('export function base64Encode(){return 1}\n')
        def cmd(binary,*args):
            env=dict(os.environ);env.setdefault('LLVM_PROFILE_FILE',str(w/'%m-%p.profraw'))
            if binary==old:env['LLVM_PROFILE_FILE']=os.devnull
            return json.loads(subprocess.check_output([binary,'--db',db,'--repo','r','--json',*args],cwd=w,env=env,stderr=subprocess.PIPE,timeout=60))
        def row(symbol):
            with sqlite3.connect(db.resolve().as_uri()+'?mode=ro',uri=True) as conn:
                return conn.execute('select f.segments from names f join node n on n.sid=f.rowid where n.repo=? and n.name=?',('r',symbol)).fetchone()[0]
        cmd(old,'index',root);before=row('base64Encode');raw=cmd(new,'explore','base64Encode');after=row('base64Encode')
        tests['prior indexed exact id reachable by upgraded reader']=any(n['name']=='base64Encode' for n in raw['nodes'])
        tests['upgraded reader did not normalize old posting']=before==after and 'encode' not in before.split()
        tests['no code from working tree']=raw['sourceBytes']==0
        src.write_text(src.read_text()+'export function base64EncodeAlt(){return 2}\n');cmd(new,'sync',root)
        updated=row('base64Encode');variant=row('base64EncodeAlt');r=cmd(new,'explore','base64EncodeAlt')
        tests['actual republished file carries new segments AND old tokens']={'base64encode','base64','encode'}<=set(updated.split()) and {'base64','encode','alt'}<=set(variant.split())
        tests['scope revision advances after source edit']=raw['revision']!=r['revision'] and any(n['name']=='base64EncodeAlt' for n in r['nodes'])
        info={'original_segments':before,'after_read':after,'after_edit_sync':updated,'new_symbol_segments':variant}
    out.write_text(json.dumps({'prior_sha256':sha(old),'current_sha256':sha(new),'harness_sha256':sha(__file__),'checks':tests,'observed':info,'passed':all(tests.values())},indent=2)+'\n');print(tests);return all(tests.values())
if __name__=='__main__':raise SystemExit(0 if run(*(Path(x).resolve() for x in sys.argv[1:])) else 1)
