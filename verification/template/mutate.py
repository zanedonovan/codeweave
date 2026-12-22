#!/usr/bin/env python3
"""Targeted negative controls for mixed-language extraction, in an isolated crate copy."""
import argparse, json, os, shutil, subprocess, tempfile
from pathlib import Path
F = [
 ("vue-kebab-component", "component.rs", 'w.lang == "vue" && t.name.contains', 'w.lang == "none" && t.name.contains'),
 ("liquid-snippet-path", "data.rs", '"snippets"', '"templates"'),
 ("mybatis-qualified-include", "data.rs", '''to.replace('.', "::")''', '''to.to_string()'''),
 ("coldfusion-query-injection", "coldfusion.rs", '"cf_script_content" | "cf_query_content" =>', '"cf_script_content" | "unused_query_content" =>'),
 ("spring-empty-key-stack","data.rs",'value.is_empty() || value.starts_with', '!value.is_empty() || value.starts_with'),
 ("utf16-source-column","mod.rs", '(self.u16off(i) - self.u16off(self.lines[n - 1])) as u32','(i - self.lines[n - 1]) as u32'),
 ("skip-raw-script-delegation","component.rs",'!t.name.eq_ignore_ascii_case("script")', '!t.name.eq_ignore_ascii_case("disabled")'),
 ("razor-view-vs-blazor", "component.rs",'e.eq_ignore_ascii_case("razor")','e.eq_ignore_ascii_case("cshtml")'),
 ("arbitrary-blazor-generic", "component.rs",".strip_prefix('T')", ".strip_prefix('Z')"),
 ("preserve-missing-column", "mod.rs", "if e.column.is_some() {", "if e.column.is_none() {"),

]
def run(root, work, target):
    folder=work/'crates';folder.mkdir()
    shutil.copytree(root/'crates'/'extract', folder/'extract')
    for d in (root/'crates').iterdir():
        if d.is_dir() and d.name!='extract': (folder/d.name).symlink_to(d,target_is_directory=True)
    (work/'verification').symlink_to(root/'verification',target_is_directory=True)
    for name in ['Cargo.toml','Cargo.lock']:shutil.copy2(root/name,work/name)
    env={**os.environ,'CARGO_TARGET_DIR':str(target)}
    args=['cargo','test','--offline','--locked','-p','cg-extract','--lib','--test','template_oracle','--test','template_boundaries']
    def check():
        try:p=subprocess.run(args,cwd=work,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,timeout=600)
        except subprocess.TimeoutExpired:return 'timeout',[]
        log=p.stdout
        if p.returncode==0:return 'green',[]
        fails=[line[5:-11].strip() for line in log.splitlines() if line.startswith('test ') and line.endswith(' ... FAILED')]
        if fails:return 'red',fails
        raise RuntimeError(f'not a failing acceptance test: {log[-1600:]}')
    base,_=check()
    if base!='green':raise RuntimeError('baseline must pass before mutation testing')
    results=[]
    for name,f,before,after in F:
        p=folder/'extract/src/templates'/f
        source=p.read_text()
        if source.count(before)!=1:raise RuntimeError('nonunique mutation anchor: '+name)
        p.write_text(source.replace(before,after))
        try: state,tests=check()
        finally:p.write_text(source)
        results.append({'mutant':name,'state':{'red':'killed','green':'survived'}.get(state,state),'failing_tests':tests})
    return {'scope':'selected logic faults, not a population-wide score','baseline':'passed','command':' '.join(args),'mutations':results}
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',type=Path,required=True);p.add_argument('--target',type=Path,required=True,help='Cargo target dir; only dependency build cache is shared, no source changes');p.add_argument('--output',type=Path,required=True);a=p.parse_args()
    with tempfile.TemporaryDirectory(prefix='template-mutation-') as tmp:
        result=run(a.root.resolve(),Path(tmp),a.target.resolve())
        a.output.write_text(json.dumps(result,indent=2)+'\n')
        if any(m['state']!='killed' for m in result['mutations']):raise SystemExit(1)
