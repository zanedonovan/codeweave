"""Check an explicit, independently obtainable pinned RN source checkout and actual C macro preprocessing."""
import hashlib,json,re,subprocess,sys
from pathlib import Path
def sha(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
FILES={'RCTBridge.mm':'9cc26cfaa8044dc9e60f04fc2bf6ab892abe9b5f74d42eaa967a3a51b37d5342','RCTBridgeModule.h':'ddd82134462cae34c49ac743215921c54958140e6b658a67e53a8ea45100f0a2','RCTUtils.m':'ce3c686b5324cecc25b4be185d1a32fe541046c319c34d7caae33a9bd23595e2'}
def run(root,ts):
    assert {k:sha(root/k)for k in FILES}==FILES
    txt={k:(root/k).read_text().splitlines()for k in FILES}
    fn=' '.join(s.strip()for s in txt['RCTBridge.mm'][74:81]);assert fn=='NSString *name = [cls moduleName]; if (name.length == 0) { name = NSStringFromClass(cls); }  return RCTDropReactPrefixes(name); }'
    rules=' '.join(s.strip()for s in txt['RCTUtils.m'][1029:1039]);assert re.search(r'if \(\[s hasPrefix:@"RK"\]\) \{ return \[s substringFromIndex:2\]; \} else if \(\[s hasPrefix:@"RCT"\]\) \{ return \[s substringFromIndex:3\]; \}  return s;',rules)
    macro='\n'.join(txt['RCTBridgeModule.h'][69:79]);checks=[]
    for arg in ('','RKPayments','RCTRCTBills','Billing'):
        prep=subprocess.check_output(['cc','-E','-P','-x','c','-'],input=(macro+'\nRCT_EXPORT_MODULE('+arg+')\n').encode()).decode()
        assert 'moduleName' in prep and 'return @ "'+arg+'";' in prep and 'RCTRegisterModule(self)' in prep
        checks.append(arg)
    fixture=Path(__file__).resolve().parents[1]/'scip19/fixture'
    assert subprocess.check_output(['node',ts,'--version'],text=True).strip()=='Version 6.0.3'
    x=subprocess.check_output(['node',ts,'--noEmit','--traceResolution','--project',fixture/'tsconfig.json'],cwd=fixture,text=True)
    assert re.search(r"Module name './store\.js' was successfully resolved to '[^']*/store\.ts'",x)
    return dict(sdk='facebook/react-native v0.73.0',revision='1eb4bf0d3af1fe267f5de6bf4bbe1e65d41fea1b',tag_object='3f8e4d297b6cb0c777644245d420fc888a5135e3',source_directory='packages/react-native/React/Base',source_sha256=FILES,preprocessed_actual_macro_inputs=checks,class_fallback_lines='RCTBridge.mm:75-80',prefix_policy_lines='RCTUtils.m:1030-1039',tsc='6.0.3 --noEmit --traceResolution',actual_compiler_import={'from':'use.ts','specifier':'./store.js','resolved':'store.ts'},script_sha256=sha(Path(__file__)),scope='Actual C preprocessor output for the original Objective-C SDK macro, verified original module name source policy, not iOS runtime; separate actual TypeScript module-resolution check.')
if __name__=='__main__':
    root,ts,out=map(lambda s:Path(s).resolve(),sys.argv[1:]);out.write_text(json.dumps(run(root,ts),indent=2)+'\n')
