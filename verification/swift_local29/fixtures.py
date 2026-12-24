"""Read exact pinned Swift literal and define controlled compiler/graph fixtures."""
import hashlib,json,subprocess
from pathlib import Path
HERE=Path(__file__).resolve().parent
PIN='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
SOURCE_SHA='ed1ba17aa8a0cf147176d820688ee300528272cd55a160c23a030c818884ec99'
ORIGINAL_SHA='a816d9edb841bda4b25e1ab98a77c3c34e4d2b56f6ff87771992c2e184468f91'
def sha_bytes(v): return hashlib.sha256(v).hexdigest()
def sha(p):
    with p.open('rb') as f: return hashlib.file_digest(f,'sha256').hexdigest()
def original(up):
    raw=subprocess.check_output(['git','-C',up,'show',PIN+':__tests__/resolution.test.ts'])
    assert sha_bytes(raw)==SOURCE_SHA
    v=json.loads(subprocess.check_output(['node',HERE/'fixture.cjs',up],input=raw))
    assert sha_bytes(v['source'].encode())==ORIGINAL_SHA
    return v

def cases(up):
    s=original(up)['source']
    assert s=='class Logger { func log() -> Int { return 1 } }\nfunc use() -> Int { let lg = Logger(); return lg.log() }\n'
    other='class Other { func log() -> Int { return 2 } }\n'
    out={}
    def add(label,source,compiler,link,*,extra=None,error=None):
        files={'svc.swift':source}
        if extra is not None: files['other.swift']=extra
        assert (compiler is None)==(error is not None)
        out[label]=dict(files=files,compiler=compiler,link=link,error=error)
    add('original',s,'Logger','Logger')
    add('same_named_decoy',other+s,'Logger','Logger')
    add('retarget',other+s.replace('= Logger()','= Other()'),'Other','Other')
    add('fileprivate',s.replace('func log','fileprivate func log'),'Logger','Logger')
    add('unicode_coordinates',s.replace('return lg.log','/*🧭*/ return lg.log').replace('\n','\r\n'),'Logger','Logger')
    add('other_file_import',s,'Logger','Logger',extra='import Swift\nclass Unrelated {}\n')
    add('other_file_unrelated_tuple',s,'Logger','Logger',extra='let (unrelated, more) = (2,3)\n')
    add('typed_local',s.replace('let lg','let lg: Logger'),'Logger',None)
    add('mutable_local',s.replace('let lg','var lg'),'Logger',None)
    add('actual_rebinding',s.replace('let lg','var lg').replace('return lg.log()','lg = Logger(); return lg.log()'),'Logger',None)
    add('initializer',s.replace('class Logger {','class Logger { init() {}\n'),'Logger',None)
    add('default_argument',s.replace('func log()','func log(_ n: Int = 0)'),'Logger',None)
    add('other_file_extension',s,'Logger',None,extra='extension Logger { func unrelated() {} }\n')
    add('other_file_int_alias',s,'Logger',None,extra='typealias Int = Swift.Int\n')
    add('explicit_import', 'import Swift\n'+s,'Logger',None)
    add('private',s.replace('func log','private func log'),None,None,error='inaccessible due to')
    add('static',s.replace('func log','static func log'),None,None,error='static member')
    add('missing',s.replace('lg.log()','lg.missing()'),None,None,error='has no member')
    add('wrong_arity',s.replace('func log()','func log(_ n: Int)'),None,None,error='missing argument')
    add('optional',s.replace('lg.log()','lg?.log()'),None,None,error='optional chaining')
    add('assignment_to_let',s.replace('return lg.log()','lg = Logger(); return lg.log()'),None,None,error="is a 'let' constant")
    add('other_file_duplicate',s,None,None,extra='class Logger {}\n',error='invalid redeclaration')
    add('other_file_typealias',s,None,None,extra='class Other {}\ntypealias Logger = Other\n',error='invalid redeclaration')
    add('other_file_tuple_binding',s,None,None,extra='let (Logger, more) = (2,3)\n',error='invalid redeclaration')
    return out
