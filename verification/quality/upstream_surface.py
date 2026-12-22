#!/usr/bin/env python3
"""Regenerate the upstream feature inventory from the pinned source; never execute project code.
This lists contracts, not feature parity. Flags, aliasing and matching return shapes require independent tests."""
import argparse,hashlib,json,re,subprocess
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__);p.add_argument('upstream',type=Path);a=p.parse_args()
pin='0be8aa41994daa80a3f2262bed4c6ff12dc4494b'
def read(path):return subprocess.check_output(['git','-C',a.upstream,'show',pin+':'+path],text=True)
def filelist(prefix):return subprocess.check_output(['git','-C',a.upstream,'ls-tree','-r','--name-only',pin,'--',prefix],text=True).splitlines()
def sub(text,start,end):
    return text.split(start,1)[1].split(end,1)[0]
def keys(text):
    return re.findall(r"^  ([a-z0-9_]+):\s+",text,re.M)
def results():
    path='src/bin/codegraph.ts';cli=read(path);cmds={}
    ms=list(re.finditer(r"\.command\('([^']+)'([^)]*)\)",cli))
    opt=r"(?:\.option\(|new Option\()\s*['\"]([^'\"]+)['\"]"
    for i,m in enumerate(ms):
        usage=m.group(1);decl=cli[m.end():ms[i+1].start() if i+1<len(ms) else len(cli)].split('.action(',1)[0]
        cmds[usage.split()[0]]={'upstream_usage':usage,'hidden':'hidden: true' in m.group(2),'declared_options':re.findall(opt,decl),'declared_aliases':re.findall(r"\.alias\(['\"]([^'\"]+)",decl),'source':path+':'+str(1+cli[:m.start()].count('\n'))}
    graph=read('src/extraction/grammars.ts');grammars=keys(sub(graph,'WASM_FILES','};')) if 'WASM_FILES' in graph else keys(graph.split('export const EXTENSION_MAP:')[0])
    exmap=dict(re.findall(r"^  '([^']+)': '([^']+)'",sub(graph,'export const EXTENSION_MAP:','};'),re.M))
    strategies=read('src/extraction/languages/index.ts');extract=sorted(set(re.findall(r"^  ([a-z0-9_]+): [A-Za-z]+Extractor",strategies,re.M)))
    tools=read('src/mcp/tools.ts');tnames=sorted(set(re.findall(r"name: '(spannercg_[a-z_]+)'",tools)))
    f=read('src/resolution/frameworks/index.ts');registered=re.findall(r'^  (\w+Resolver),$',sub(f,'const FRAMEWORK_RESOLVERS: FrameworkResolver[] = [','];'),re.M)
    sync=read('src/resolution/callback-synthesizer.ts');passes=re.findall(r"name: '([^']+)'",sub(sync,'export const SYNTH_PASSES: SynthPassDef[] = [','];'))
    installers=re.findall(r'^  (\w+)Target,?$',sub(read('src/installer/targets/registry.ts'),'Object.freeze([',']);'),re.M)
    return dict(upstream=pin,cli=cmds,program_or_precommand_options=re.findall(opt,cli[:ms[0].start()]),mcp=tnames,wasm_grammars=sorted(set(grammars)),registered_visitor_languages=extract,extension_defaults=dict(sorted(exmap.items())),special_extraction_sources=[x for x in filelist('src/extraction') if re.fullmatch(r'src/extraction/[\w-]+-extractor\.ts',x)],registered_framework_resolvers=registered,callback_synthesis_passes=passes,pre_synthesis_go_steps=['goCrossFileMethodContainsEdges','goImplementsEdges'],installer_targets=installers,project_config_keys=re.findall(r'^  (\w+)\?:',read('src/project-config.ts')[:read('src/project-config.ts').find('interface ParsedConfig')],re.M),source_components=['src/context','src/db','src/graph','src/index.ts','src/installer','src/mcp','src/portal','src/registry','src/search','src/setup','src/sync','src/upgrade'])
d=results()
assert len(d['cli'])==25 and len(d['mcp'])==9 and len(d['registered_visitor_languages'])==31 and len(d['installer_targets'])==8, {k:len(v) for k,v in d.items()}
print(json.dumps(d,indent=2,ensure_ascii=False))
