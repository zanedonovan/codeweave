"""Fresh archive-bound original runtime bodies; never a stable release gate."""
import base64
from collections import defaultdict
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import whole_body as Q
import extraction_shards
import graph_archive_profiles
import framework_archive_profiles
import synthesis_archive_profiles
import route_shards
import source_utility_shards
import preparse_utility_shards
import core_query_shards
import import_catalog_profiles
import import_catalog_probe
import context_archive_profiles as CP
import context_archive_lane as CL
import graph_navigation_profiles as GP
import graph_navigation_lane as GL
import graph_navigation_probe as GN
import scip_inspection_profiles as SP
import scip_inspection_lane as SL
import scip_inspection_probe as SN
import checkout_archive_profiles as XP
import checkout_archive_lane as XL
import worktree_session_receipt as WT
import public_mcp_profiles as MP
import public_mcp_lane as ML
import core_query_probe
import route_probe
import library_probe as L

HERE = Path(__file__).resolve().parent
V = HERE.parent
# Official node-v24.24.0-linux-x64.tar.xz, verified against Node.js SHASUMS256.txt:
# e18f625c59096773a08eabc889e41a9b44a265478ca3ad36441b66f8216dde17
NODE_SHA = '33a44002e9325102d5c6b62ded489d780fa5de598991538bc3c83187718ce48f'
DEPS_SHA = 'a90e0d1f07a7a40856ad735331f3d2933f1bfd67e6e88dc6add88edc5452a95d'
PACKAGE = {'package.json': '675f1424a7f1fb37f63e0a13070ff50888c4dda2269bd144707b266ca4dc0efb',
           'package-lock.json': '809c106c5171d95f84a7459293f643e88f7baea13aa61cbed05cea41667b98f0'}
SETUP = b"import {beforeEach,expect} from 'vitest';beforeEach(()=>{expect.hasAssertions()});"
PROFILES = {
    'receiver': dict(runner='receiver_bodies/run.py', selector='receiver_bodies/sites.cjs',
                     sources={'resolution':'ed1ba17aa8a0cf147176d820688ee300528272cd55a160c23a030c818884ec99'},
                     manifest='c0354389f9c4b4e2fdfea329b59bcf5d3f29132846e206bd048bb82562b42ef9', count=29, declarations=9,
                     groups=('Local-variable receiver-type inference (#1108)','Literal receivers and nested-local scope (#1230)','Go field-chain receiver calls (#1276)','Imported singleton instance-method calls (#1292)'),
                     aliases=('../src/resolution/name-matcher','../src/resolution/import-resolver','../src/resolution/frameworks','../src/resolution','../src/db/queries','../src/db','../src'),
                     drivers=['receiver_bodies/adapter.mjs','resolution_bodies/run.py','resolution_bodies/adapter.mjs'],
                     copies={'adapter.mjs':'receiver_bodies/adapter.mjs','resolution-base.mjs':'resolution_bodies/adapter.mjs'}),
    'value': dict(runner='value_bindings/run.py', selector='extended_bodies/select.cjs',
                  sources={'function-ref':'8b8d5415fa9d66f73144cd02657672b1d0282338812a0368779b09e2472689d5',
                           'value-reference-edges':'2d90a30e14819d690ba67d7b18a7aa06d0e4bc3fd7c279e2f5954b8b4d078d8a'},
                  manifest='4a6c39d235040ba3b3de1122602f84360787051557be6543166d97a0286260f0', count=49, declarations=49,
                  groups=('Function-as-value capture (#756)','value-reference edges'),aliases=('../src/extraction/grammars','../src'),
                  drivers=['value_bindings/adapter.mjs','portable_bodies/adapter.mjs'],
                  copies={'adapter.mjs':'value_bindings/adapter.mjs','cli-core.mjs':'portable_bodies/adapter.mjs'}),
    'project_policy':dict(runner='project_policy/run.py',selector='quality/phase16_sites.cjs',
                          sources={'include-config':'0ee9520f1ff692b05a455b4f7218b687a41048413034049da2a1f51c5c5c1e4a',
                                   'exclude-config':'bdbc172b262737eca84e03b3723ef45a09f706165cf27c40475baf29ca651fc6',
                                   'extension-mapping':'eee552cf6a46ed12d0b2b9fd0feed6fa4e87da560d82b010f7c328f9374c25ea'},
                          manifest='5c2cc7fce857eb92fb582125bb9b25e1b65ec47392019bb65869f7b1df87aa03',count=24,declarations=24,
                          sites={'include-config':[57,61,66,71,76,81,94,105],'exclude-config':[48,52,57,62,67,72,79,90],
                                 'extension-mapping':[67,71,76,81,86,91,96,101]},
                          unsupported_contracts={('include-config.test.ts',94):'mtime-cache contract: adapter reads fresh process',
                                                 ('exclude-config.test.ts',79):'mtime-cache contract: adapter reads fresh process',
                                                 ('extension-mapping.test.ts',101):'mtime-cache contract: adapter reads fresh process'},
                          aliases=('../src/project-config',),drivers=['project_policy/adapter.mjs'],
                          copies={'adapter.mjs':'project_policy/adapter.mjs'}),
    'project_config':dict(runner='project_config/run.py',selector='quality/phase16_sites.cjs',
                          sources={'include-ignored-config':'3789a7dc34ee6e9c0976515ea7821bdc38b5e0622e9b5b1d0ea3951d563f6a84',
                                   'index-command':'b4d3ff7eb0c61045e039a96ad07ee8944ad82c4c3753443701395ec687b5a1af'},
                          manifest='53a8dcb5f99b820732e254184339f3e9645e57ed00ded9cb9de56c65827a0d0a',count=20,declarations=20,
                          sites={'include-ignored-config':[43,47,52,57,62,67,72,78,90,111,116,127,133,139,146],
                                 'index-command':[82,100,113,154,193]},
                          unsupported_contracts={('include-ignored-config.test.ts',78):'mtime-cache contract: adapter reads fresh process'},
                          aliases=('../src/project-config','../src/db','../src'),
                          drivers=['project_config/adapter.mjs','project_config/launcher.cjs','quality/reference_build.py'],
                          copies={'adapter.mjs':'project_config/adapter.mjs','dist/bin/codegraph.js':'project_config/launcher.cjs'},
                          requires_reference_build=True),
}
PROFILES.update(extraction_shards.profiles())
PROFILES.update(graph_archive_profiles.profiles())
PROFILES.update(framework_archive_profiles.profiles())
PROFILES.update(synthesis_archive_profiles.profiles())
PROFILES.update(route_shards.profiles())
PROFILES.update(source_utility_shards.profiles())
PROFILES.update(preparse_utility_shards.profiles())
PROFILES.update(core_query_shards.profiles())
PROFILES.update(import_catalog_profiles.profiles())
PROFILES.update(CP.profiles())
PROFILES.update(GP.profiles())
PROFILES.update(XP.profiles())
PROFILES.update(MP.profiles())
PROFILES.update(SP.profiles())
COMMON = ['quality/fresh_runtime_matrix.py','quality/runtime_assertion_spans.cjs','quality/coverage.py','portable_bodies/run.py','portable_bodies/owned_vitest.py','portable_bodies/owned_esbuild.cjs']

def is_utility(profile):return PROFILES[profile].get('subject')=='library-probe' and PROFILES[profile].get('family')=='source-utility'
def is_preparse(profile):return PROFILES[profile].get('subject')=='library-probe' and PROFILES[profile].get('family')=='preparse-utility'
def is_extraction(profile):return PROFILES[profile].get('subject')=='library-probe' and not (is_utility(profile) or is_preparse(profile))
def is_route(profile):return PROFILES[profile].get('subject')=='route-probe'
def is_core(profile):return PROFILES[profile].get('subject')=='core-query-probe'
def is_import_catalog(profile):return PROFILES[profile].get('subject')=='import-catalog-probe'
def is_probe(profile):return is_extraction(profile) or is_route(profile) or is_utility(profile) or is_core(profile) or is_preparse(profile) or is_import_catalog(profile)
def is_context(profile):return PROFILES[profile].get('subject')=='archive-cli' and PROFILES[profile].get('family')=='context-navigation'
def is_directory_scope(profile):return PROFILES[profile].get('family')==XP.SCOPE_NAME and PROFILES[profile].get('subject')=='archive-cli'
def is_checkout_sync(profile):return PROFILES[profile].get('family')==XP.SYNC_NAME and PROFILES[profile].get('subject')=='archive-cli'
def is_worktree(profile):return PROFILES[profile].get('family')==XP.WORKTREE_NAME and PROFILES[profile].get('subject')=='archive-cli'
def is_checkout(profile):return is_directory_scope(profile) or is_checkout_sync(profile) or is_worktree(profile)
def is_public_mcp(profile):return PROFILES[profile].get('subject')=='archive-cli' and PROFILES[profile].get('family') in (MP.NODE,MP.EXPLORE,MP.DYNAMIC,MP.BUDGET,*MP.EXTRA)
def is_graph(profile):return PROFILES[profile].get('subject')=='archive-cli' and not is_context(profile) and not is_checkout(profile) and not is_public_mcp(profile)
def is_synthesis(profile):return is_graph(profile) and PROFILES[profile].get('family')=='synthesis-graph'
def is_navigation_mixed(profile):return PROFILES[profile].get('subject')==GP.ROLE
def is_scip_inspection(profile):return PROFILES[profile].get('subject')==SP.ROLE
def needs_source_audit(profile):return is_probe(profile) or is_graph(profile) or is_context(profile) or is_navigation_mixed(profile) or is_scip_inspection(profile) or is_checkout(profile) or is_public_mcp(profile)
def setup_bytes(profile):return SL.SETUP.read_bytes() if is_scip_inspection(profile) else (HERE/'public_mcp_assertions.mjs').read_bytes() if is_public_mcp(profile) else XL.WORKTREE_SETUP.read_bytes() if is_worktree(profile) else XL.SETUP.read_bytes() if is_checkout(profile) else (GL.SETUP.read_bytes() if is_navigation_mixed(profile) else (CL.SETUP.read_bytes() if is_context(profile) else SETUP))
def binding_key(profile):return 'scip_subject' if is_scip_inspection(profile) else 'mixed_subject' if is_navigation_mixed(profile) else ('subject' if is_probe(profile) else 'member')
def copy_key(profile):return 'copied_probe_sha256' if is_probe(profile) else 'copied_member_sha256'
def report_key(profile):return 'probe_sha256' if is_probe(profile) else 'binary_sha256'
def mixed_hash(binding,stamp=None):
    Q.need(set(binding)=={'member','graph_probe_receipt'},'wrong mixed subject fields')
    member,probe=binding['member'],binding['graph_probe_receipt']
    Q.need('probe_sha256' not in member and probe['scope']==GN.SCOPE and probe['archive_member']==member,'wrong mixed archive/probe authority')
    Q.need(stamp is None or probe['stamp']==stamp,'wrong mixed attempt')
    for digest in (member['member_sha256'],probe['probe_sha256']):
        Q.need(isinstance(digest,str) and re.fullmatch(r'[0-9a-f]{64}',digest) is not None,'invalid mixed digest')
    Q.need(member['member_sha256']!=probe['probe_sha256'],'mixed subject substitution')
    return probe['probe_sha256']

def scip_hash(binding,stamp=None):
    Q.need(set(binding)=={'member','scip_probe_receipt'},'wrong SCIP inspection subject fields')
    member,probe=binding['member'],binding['scip_probe_receipt']
    Q.need('probe_sha256' not in member and probe['scope']==SN.SCOPE and probe['archive_member']==member,'wrong SCIP archive/probe authority')
    Q.need(stamp is None or probe['stamp']==stamp,'wrong SCIP inspection attempt')
    for digest in (member['member_sha256'],probe['probe_sha256']):
        Q.need(isinstance(digest,str) and re.fullmatch(r'[0-9a-f]{64}',digest) is not None,'invalid SCIP inspection digest')
    Q.need(member['member_sha256']!=probe['probe_sha256'],'SCIP inspection subject substitution')
    return probe['probe_sha256']

def binding_hash(profile,binding):
    if is_scip_inspection(profile):
        scip_hash(binding)
        return binding['member']['member_sha256']
    Q.need('scip_probe_receipt' not in binding,'foreign SCIP inspection subject')
    if is_navigation_mixed(profile):
        mixed_hash(binding)
        return binding['member']['member_sha256']
    Q.need('graph_probe_receipt' not in binding and 'member' not in binding,'foreign mixed subject')
    if is_probe(profile):
        expected_scope=import_catalog_probe.SCOPE if is_import_catalog(profile) else (core_query_probe.SCOPE if is_core(profile) else (route_probe.SCOPE if is_route(profile) else L.SCOPE))
        Q.need(binding.get('scope')==expected_scope and 'member_sha256' not in binding,'wrong library subject')
        return binding['probe_sha256']
    Q.need('probe_sha256' not in binding,'ambiguous archive subject')
    return binding['member_sha256']

def subject_digest(profile,exe):
    return L.held_digest(exe,L.PROBE_LIMIT) if is_probe(profile) or is_navigation_mixed(profile) or is_scip_inspection(profile) or is_checkout(profile) or is_public_mcp(profile) else Q.digest(exe)

def mixed_fence(profile,graph_exe,binding,stamp):
    Q.need((graph_exe is not None)==is_navigation_mixed(profile),'wrong optional mixed executable')
    if graph_exe is not None:
        Q.need(graph_exe.absolute()==graph_exe.resolve(strict=True),'noncanonical transferred graph probe')
        Q.need(L.held_digest(graph_exe,L.PROBE_LIMIT)==mixed_hash(binding,stamp),'mixed graph executable changed')


def scip_fence(profile,scip_exe,binding,stamp):
    Q.need((scip_exe is not None)==is_scip_inspection(profile),'wrong optional SCIP executable')
    if scip_exe is not None:
        Q.need(scip_exe.absolute()==scip_exe.resolve(strict=True),'noncanonical transferred SCIP probe')
        Q.need(L.held_digest(scip_exe,L.PROBE_LIMIT)==scip_hash(binding,stamp),'SCIP executable changed')


def extraction_audit(profile,up,node):
    spec=PROFILES[profile];file,=spec['sources'];raw=(up/'__tests__'/(file+'.test.ts')).read_bytes()
    Q.need(Q.sha(raw)==spec['sources'][file],'wrong extraction audit source')
    return json.loads(subprocess.check_output([node,HERE/'extraction_shard_audit.cjs',up],input=json.dumps({'file':file+'.test.ts','source':raw.decode(),'lines':spec['sites'][file]}).encode(),timeout=30))

def context_audit(profile,up,node):
    spec=PROFILES[profile];raw=(up/'__tests__/context.test.ts').read_bytes()
    Q.need(Q.sha(raw)==spec['sources']['context'],'wrong context audit source')
    return json.loads(subprocess.check_output([node,HERE/'context_archive_audit.cjs',up],input=json.dumps({'file':'context.test.ts','source':raw.decode(),'lines':spec['sites']['context']}).encode(),timeout=30))

def checkout_audit(profile,up,node):
    spec=PROFILES[profile];file,=spec['sources'];raw=(up/'__tests__'/(file+'.test.ts')).read_bytes()
    Q.need(Q.sha(raw)==spec['sources'][file],'wrong checkout audit source')
    audit='checkout_publication_audit.cjs' if spec.get('publication_role') else ('worktree_archive_audit.cjs' if is_worktree(profile) else 'checkout_archive_audit.cjs')
    result=json.loads(subprocess.check_output([node,HERE/audit,up],input=json.dumps({'file':file+'.test.ts','source':raw.decode(),'lines':spec['sites'][file]}).encode(),timeout=30))
    if spec.get('publication_role'):Q.need(Q.sha(canonical(result))==spec['publication_audit'],'changed reviewed publication API closure')
    return result

def public_mcp_audit(profile,up,node):
    spec=PROFILES[profile];out={}
    for file,h in spec['sources'].items():
        raw=(up/'__tests__'/(file+'.test.ts')).read_bytes()
        Q.need(Q.sha(raw)==h,'wrong public MCP audit source')
        out[file]=json.loads(subprocess.check_output([node,HERE/('public_mcp_extra_audit.cjs' if profile in MP.EXTRA else 'public_mcp_audit.cjs'),up],input=json.dumps({'file':file+'.test.ts','source':raw.decode(),'lines':spec['sites'][file]}).encode(),timeout=30))
    return out

def navigation_mixed_audit(profile,up,node):
    spec=PROFILES[profile];raw=(up/'__tests__/graph.test.ts').read_bytes()
    Q.need(Q.sha(raw)==spec['sources']['graph'],'wrong mixed graph source')
    return json.loads(subprocess.check_output([node,HERE/'graph_navigation_audit.cjs',up],input=json.dumps({'file':'graph.test.ts','source':raw.decode(),'lines':spec['sites']['graph']}).encode(),timeout=30))

def scip_inspection_audit(profile,up,node):
    spec=PROFILES[profile];file,=spec['sources'];raw=(up/'__tests__'/(file+'.test.ts')).read_bytes()
    Q.need(Q.sha(raw)==spec['sources'][file],'wrong SCIP audit source')
    return json.loads(subprocess.check_output([node,HERE/'scip_inspection_audit.cjs',up],input=json.dumps({'file':file+'.test.ts','source':raw.decode(),'lines':spec['sites'][file]}).encode(),timeout=30))

def graph_audit(profile,up,node):
    spec=PROFILES[profile]
    if is_synthesis(profile):
        out={}
        for file,h in spec['sources'].items():
            raw=(up/'__tests__'/(file+'.test.ts')).read_bytes()
            Q.need(Q.sha(raw)==h,'wrong synthesis audit source')
            out[file]=json.loads(subprocess.check_output([node,HERE/'synthesis_archive_audit.cjs',up],input=json.dumps({'file':file+'.test.ts','source':raw.decode(),'lines':spec['sites'][file]}).encode(),timeout=30))
        return out
    file,=spec['sources'];raw=(up/'__tests__'/(file+'.test.ts')).read_bytes()
    Q.need(Q.sha(raw)==spec['sources'][file],'wrong graph audit source')
    audit='framework_archive_audit.cjs' if spec.get('family')=='framework-graph' else 'graph_archive_audit.cjs'
    return json.loads(subprocess.check_output([node,HERE/audit,up],input=json.dumps({'file':file+'.test.ts','source':raw.decode(),'lines':spec['sites'][file]}).encode(),timeout=30))

def route_audit(profile,up,node):
    spec=PROFILES[profile];file,=spec['sources'];raw=(up/'__tests__'/(file+'.test.ts')).read_bytes()
    Q.need(Q.sha(raw)==spec['sources'][file],'wrong route audit source')
    return json.loads(subprocess.check_output([node,HERE/'route_shard_audit.cjs',up],input=json.dumps({'file':file+'.test.ts','source':raw.decode(),'lines':spec['sites'][file]}).encode(),timeout=30))

def utility_audit(profile,up,node):
    spec=PROFILES[profile];file,=spec['sources'];raw=(up/'__tests__'/(file+'.test.ts')).read_bytes()
    Q.need(Q.sha(raw)==spec['sources'][file],'wrong utility audit source')
    audit='preparse_utility_audit.cjs' if spec.get('family')=='preparse-utility' else 'source_utility_audit.cjs'
    return json.loads(subprocess.check_output([node,HERE/audit,up],input=json.dumps({'file':file+'.test.ts','source':raw.decode(),'lines':spec['sites'][file]}).encode(),timeout=30))

def core_audit(profile,up,node):
    spec=PROFILES[profile];file,=spec['sources'];raw=(up/'__tests__'/(file+'.test.ts')).read_bytes()
    Q.need(Q.sha(raw)==spec['sources'][file],'wrong core audit source')
    return json.loads(subprocess.check_output([node,HERE/'core_query_audit.cjs',up],input=json.dumps({'file':file+'.test.ts','source':raw.decode(),'lines':spec['sites'][file]}).encode(),timeout=30))

def import_catalog_audit(profile,up,node):
    spec=PROFILES[profile];file,=spec['sources'];raw=(up/'__tests__'/(file+'.test.ts')).read_bytes()
    Q.need(Q.sha(raw)==spec['sources'][file],'wrong import catalog audit source')
    return json.loads(subprocess.check_output([node,HERE/spec.get('audit','import_catalog_audit.cjs'),up],input=json.dumps({'file':file+'.test.ts','source':raw.decode(),'lines':spec['sites'][file]}).encode(),timeout=30))

def source_inventory(label,cwd,up):
    source=cwd/'src'
    if label=='native':
        Q.need(not source.is_symlink() and not source.exists(),'native source fallback present')
        return {'native_source_absent':True}
    Q.need(source.is_symlink() and source.resolve(strict=True)==up/'src','wrong reference source link')
    return {'reference_source_link':str(up/'src')}

def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    sys.modules[name] = mod
    spec.loader.exec_module(mod)
    return mod

def canonical(value):
    return json.dumps(value,ensure_ascii=False,sort_keys=True,separators=(',',':')).encode()

def checked_blob(root, relative, commit):
    path=root/relative
    Q.need(path.is_file() and not path.is_symlink(),'nonregular tracked runtime driver: '+relative)
    raw=path.read_bytes()
    Q.need(raw==subprocess.check_output(['git','-C',root,'show',commit+':'+relative]),'tracked driver changed: '+relative)
    return Q.sha(raw)

def driver_hashes(profile, commit):
    spec=PROFILES[profile]
    return {p:checked_blob(Q.ROOT,'verification/'+p,commit) for p in sorted(set(COMMON+[spec['runner'],spec['selector'],*spec['drivers']]))}

def dependency_inventory(root):
    """Independently match complete installed Node package bytes to reviewed digest."""
    root=root.resolve(strict=True); members={}
    def walk(p):
        st=p.lstat(); rel=p.relative_to(root).as_posix(); mode=stat.S_IMODE(st.st_mode)
        if stat.S_ISLNK(st.st_mode):
            target=os.readlink(p)
            Q.need(not Path(target).is_absolute() and (p.parent/target).resolve(strict=True).is_relative_to(root),'external dependency link')
            members[rel]={'mode':mode,'type':'symlink','target':target}
        elif stat.S_ISDIR(st.st_mode):
            members[rel]={'mode':mode,'type':'dir'}
            for n in sorted(p.iterdir()):walk(n)
        elif stat.S_ISREG(st.st_mode):members[rel]={'mode':mode,'type':'file','bytes':st.st_size,'sha256':Q.digest(p)}
        else: raise ValueError('unsupported dependency member')
    walk(root)
    digest=Q.sha(canonical(members))
    Q.need(len(members)==12112 and digest==DEPS_SHA,'unreviewed Node dependency installation')
    return digest

def reference_build_sha(receipt,up,node,stamp):
    return load('runtime_reference_build',HERE/'reference_build.py').validate(receipt,up,node,stamp)

def check_node_runtime(node):
    observed=Q.digest(node)
    Q.need(observed==NODE_SHA,'unreviewed Node runtime: sha256='+observed)
    return observed


def input_fence(profile, up, exe, stamp, member, node,reference_build=None,*,context_retention="default",graph_exe=None,scip_exe=None):
    Q.clean_revision(Q.ROOT,stamp['commit']);Q.clean_revision(up,Q.PIN)
    Q.need(subject_digest(profile,exe)==binding_hash(profile,member),'runtime subject changed')
    if is_probe(profile):Q.need(member['stamp']==stamp,'wrong library subject attempt')
    mixed_fence(profile,graph_exe,member,stamp)
    scip_fence(profile,scip_exe,member,stamp)
    check_node_runtime(node)
    Q.need(not Q.git(up,'ls-files','--others','--exclude-standard','--','src','__tests__'),'untracked upstream source')
    for p,h in PACKAGE.items():Q.need(Q.digest(up/p)==h,'upstream package pin changed')
    for f,h in PROFILES[profile]['sources'].items():Q.need(Q.digest(up/'__tests__'/(f+'.test.ts'))==h,'upstream original bytes changed')
    facts=dict(stamp=stamp,**{binding_key(profile):member},drivers=driver_hashes(profile,stamp['commit']),node=NODE_SHA,
               dependencies=dependency_inventory(up/'node_modules'),sources=PROFILES[profile]['sources'])
    Q.need(context_retention in ('default','retained') and (is_context(profile) or context_retention=='default'),'invalid context retention scope')
    if is_context(profile):facts['context_retention']=context_retention
    if PROFILES[profile].get('requires_reference_build'):
        facts['reference_build_sha256']=reference_build_sha(reference_build,up,node,stamp)
    return Q.sha(canonical(facts))

def selector_rows(profile,up,node):
    spec=PROFILES[profile]; inputs={f:(up/'__tests__'/(f+'.test.ts')).read_bytes() for f in spec['sources']}
    for f,b in inputs.items(): Q.need(Q.sha(b)==spec['sources'][f],'original source mismatch')
    if 'sites' in spec:
        rows=[]
        for f,b in inputs.items():
            lines=spec['sites'][f]
            payload=json.dumps(dict(file=f+'.test.ts',source=b.decode(),lines=lines)).encode()
            part=json.loads(subprocess.check_output([node,V/spec['selector'],up],input=payload,timeout=30))
            Q.need(sorted(r['line'] for r in part)==sorted(lines),'wrong selected declaration sequence')
            rows.extend(part)
        validate_manifest(profile,rows)
        return rows
    if profile=='receiver':payload=inputs['resolution']
    else:
        groups={'function-ref':'Function-as-value capture (#756)','value-reference-edges':'value-reference edges'}
        payload=json.dumps({f+'.test.ts':dict(source=b.decode(),groups=[groups[f]]) for f,b in inputs.items()}).encode()
    rows=json.loads(subprocess.check_output([node,V/spec['selector'],up],input=payload,timeout=30))
    validate_manifest(profile,rows)
    return rows

def assertion_spans(profile,up,node,rows):
    """Derive exact matcher-token and call-expression spans from pinned source AST."""
    spec=PROFILES[profile];payload={}
    for f,h in spec['sources'].items():
        filename=f+'.test.ts';raw=(up/'__tests__'/filename).read_bytes()
        Q.need(Q.sha(raw)==h,'original matcher source mismatch')
        payload[filename]={'source':raw.decode(),'lines':sorted({r['line'] for r in rows if r['file']==filename})}
    spans=json.loads(subprocess.check_output([node,HERE/'runtime_assertion_spans.cjs',up],input=json.dumps(payload).encode(),timeout=30))
    want={(r['file'],r['line']):r['expect_sites'] for r in rows}
    got={(r['file'],r['line']):r['expect_sites'] for r in spans}
    Q.need(len(spans)==len(got) and want==got,'matcher declaration/count changed')
    return spans


def matcher_frame(frame,spans):
    """Require matcher identifier token (not even matcher argument evaluation)."""
    if frame is None:return False
    p=(frame['line'],frame['column'])
    return any(tuple(m['matcher_start'])<=p<tuple(m['matcher_end']) for m in spans)


def exact_command(profile,label,root,up,node,expected=None):
    spec=PROFILES[profile]
    bodies=['__tests__/'+n+'.test.ts' for n in spec['sources']]
    if 'sites' in spec:
        validate_manifest(profile,expected)
        Q.need([(r['file'],r['line']) for r in expected]==[(f+'.test.ts',line) for f,lines in spec['sites'].items() for line in lines],'wrong literal selector order')
        pattern='^(?:'+'|'.join(re.escape(r['title']) for r in expected)+')$'
    else: pattern=('^Resolution Module ' if profile=='receiver' else '^')+'(?:'+'|'.join(map(re.escape,spec['groups']))+') '
    argv=[str(node),'--require',str(V/'portable_bodies/owned_esbuild.cjs'),str(up/'node_modules/vitest/vitest.mjs'),'run',
          '--root',str(root),'--config',str(root/'vitest.config.mjs'),'--reporter=json','--outputFile',str(root/'result.json'),'--testNamePattern',pattern,*bodies]
    config={'resolve':{'alias':[{'find':a,'replacement':str(root/'adapter.mjs')} for a in spec['aliases']] if label=='native' else []},
            'test':{'include':bodies,'setupFiles':['./assertions.mjs'],'testTimeout':45000,'hookTimeout':90000,'cache':False,
                    'maxWorkers':1,'minWorkers':1,'fileParallelism':False}}
    return argv,config


def validate_manifest(profile,rows):
    spec=PROFILES[profile]
    Q.need(len(rows)==spec['count'] and len({(r['file'],r['title']) for r in rows})==len(rows),'incomplete/duplicate runtime identities')
    keys={'file','line','title','expect_sites'} | ({'parameter_id','parameter_origin'} if profile=='receiver' else set())
    if 'sites' in spec:
        keys|={'condition','parameter_id','parameter_origin'}
        Q.need(all(r.get('condition') is None and r.get('parameter_id') is None and r.get('parameter_origin') is None for r in rows),'nonstatic policy declaration')
    Q.need(all(set(r)==keys and type(r['expect_sites']) is int and r['expect_sites']>0 for r in rows),'nonasserted declaration or changed selection fields')
    Q.need(len({(r['file'],r['line']) for r in rows})==spec['declarations'],'wrong declaration count')
    Q.need(Q.sha(canonical(sorted(rows,key=lambda x:(x['file'],x['title']))))==spec['manifest'],'changed pinned invocation manifest')

def blob(path):
    Q.need(path.is_file() and not path.is_symlink() and path.stat().st_size<=32*1024*1024,'missing/oversized runtime evidence')
    raw=path.read_bytes()
    return {'sha256':Q.sha(raw),'base64':base64.b64encode(raw).decode()}

def unblob(record):
    Q.need(set(record)=={'sha256','base64'},'invalid raw evidence shape')
    raw=base64.b64decode(record['base64'],validate=True)
    Q.need(len(raw)<=32*1024*1024 and Q.sha(raw)==record['sha256'],'raw evidence hash mismatch')
    return raw

CONFIG_LAUNCHER_PACKAGE=b'{"type":"commonjs"}'

def config_fixture(root,up,label,launcher_source="project_config/launcher.cjs"):
    """Certify the reference's actual built CLI and native direct launcher."""
    package=root/'package.json';dist=root/'dist'
    Q.need(package.is_file() and not package.is_symlink() and package.stat().st_nlink==1 and Q.digest(package)==PACKAGE['package.json'],'wrong fixture package')
    if label=='reference':
        Q.need(dist.is_symlink() and os.readlink(dist)==str(up/'dist') and dist.resolve(strict=True)==up/'dist','wrong reference dist binding')
        return {'package_sha256':Q.digest(package),'reference_dist_link':os.readlink(dist)}
    Q.need(dist.is_dir() and not dist.is_symlink() and (dist/'bin').is_dir() and not (dist/'bin').is_symlink(),'unsafe native launcher directory')
    Q.need({p.relative_to(dist).as_posix() for p in dist.rglob('*')}=={'bin','bin/package.json','bin/codegraph.js'},'unexpected native dist layout')
    manifest=dist/'bin/package.json';launcher=dist/'bin/codegraph.js'
    Q.need(all(p.is_file() and not p.is_symlink() and p.stat().st_nlink==1 for p in (manifest,launcher)) and manifest.read_bytes()==CONFIG_LAUNCHER_PACKAGE and Q.digest(launcher)==Q.digest(V/launcher_source),'wrong native direct launcher')
    return {'package_sha256':Q.digest(package),'launcher_sha256':Q.digest(launcher),'launcher_package_sha256':Q.digest(manifest)}


def measure(profile, up, exe, member, stamp,reference_build=None,*,context_retained=False,graph_exe=None,scip_exe=None):
    """Fresh executions only; preserve raw reports even if a lane is rejected."""
    spec=PROFILES[profile]; bundle={'profile':profile,'stamp':stamp,binding_key(profile):member,'status':'rejected','lanes':[]}
    if spec.get('requires_reference_build'):bundle['reference_build']=reference_build
    try:
        Q.need(type(context_retained) is bool and (is_context(profile) or not context_retained),'invalid context diagnostic mode')
        context_mode='retained' if context_retained else 'default'
        if is_context(profile):bundle['context_retention']=context_mode
        up=up.resolve();
        if is_probe(profile) or is_navigation_mixed(profile) or is_scip_inspection(profile) or is_checkout(profile) or is_public_mcp(profile):Q.need(exe.absolute()==exe.resolve(strict=True),'noncanonical transferred probe/archive')
        exe=exe.resolve();found=shutil.which('node');Q.need(found is not None,'Node unavailable')
        node=Path(found).resolve(strict=True)
        guard=load('runtime_guard',HERE/'coverage.py')
        owned=load('runtime_owned',V/'portable_bodies/owned_vitest.py')
        runner=load('runtime_comparator_'+profile,V/spec['runner'])
        lane=runner.b.portable if profile=='receiver' else runner.lane
        guard.enter_subreaper()
        fence=lambda:input_fence(profile,up,exe,stamp,member,node,reference_build,**({"context_retention":context_mode} if is_context(profile) else {}),graph_exe=graph_exe,scip_exe=scip_exe)
        bundle['input_before']=fence();bundle['expected']=selector_rows(profile,up,node)
        bundle['assertion_spans']=assertion_spans(profile,up,node,bundle['expected'])
        if is_extraction(profile):bundle['extraction_audit']=extraction_audit(profile,up,node)
        if is_route(profile):bundle['route_audit']=route_audit(profile,up,node)
        if is_utility(profile) or is_preparse(profile):bundle['utility_audit']=utility_audit(profile,up,node)
        if is_core(profile):bundle['core_audit']=core_audit(profile,up,node)
        if is_import_catalog(profile):bundle['import_catalog_audit']=import_catalog_audit(profile,up,node)
        if is_graph(profile):bundle['graph_audit']=graph_audit(profile,up,node)
        if is_context(profile):bundle['context_audit']=context_audit(profile,up,node)
        if is_navigation_mixed(profile):bundle['mixed_audit']=navigation_mixed_audit(profile,up,node)
        if is_scip_inspection(profile):bundle['scip_audit']=scip_inspection_audit(profile,up,node)
        if is_checkout(profile):bundle['checkout_audit']=checkout_audit(profile,up,node)
        if is_public_mcp(profile):bundle['public_mcp_audit']=public_mcp_audit(profile,up,node)
        bundle['driver_sha256']=driver_hashes(profile,stamp['commit'])
        def execute(argv,*,cwd,env,capture_output,timeout):
            Q.need(cwd.name in ('reference','native') and cwd.name not in [r['label'] for r in bundle['lanes']],'duplicate or unknown runtime lane')
            # Both comparator profiles copy an archive member into the temporary fixture. Bind the actual copy.
            copy=Path(env['CODEWEAVE_BODY_BINARY']);Q.need(copy.is_file() and not copy.is_symlink() and copy.stat().st_nlink==1 and subject_digest(profile,copy)==binding_hash(profile,member),'wrong fixture member')
            for f,h in spec['sources'].items():Q.need(Q.digest(cwd/'__tests__'/(f+'.test.ts'))==h,'wrong copied source')
            Q.need((cwd/'assertions.mjs').read_bytes()==setup_bytes(profile),'missing assertion guard')
            config=(cwd/'vitest.config.mjs').read_bytes()
            want_argv,want_config=exact_command(profile,cwd.name,cwd,up,node,bundle['expected'])
            Q.need(list(map(os.fspath,argv))==want_argv and json.loads(config.decode().removeprefix('export default '))==want_config,'unexpected actual runtime command/config')
            def copied_inputs():
                if cwd.name=='native':
                    for target,source in spec['copies'].items():Q.need(Q.digest(cwd/target)==Q.digest(V/source),'changed copied adapter/transport')
                if is_public_mcp(profile):
                    Q.need(Q.digest(cwd/'public-mcp-state.mjs')==Q.digest(HERE/'public-mcp-state.mjs'),'changed public MCP recorder state')
            copied_inputs()
            fixture=config_fixture(cwd,up,cwd.name,spec.get("launcher","project_config/launcher.cjs")) if spec.get('requires_reference_build') else None
            # Keep provider use disabled while preserving the original fixture home and CLI environment.
            allow={'HOME','TMPDIR','XDG_CONFIG_HOME','XDG_CACHE_HOME','VITE_USER_NODE_ENV','GIT_CONFIG_GLOBAL','GIT_CONFIG_NOSYSTEM','CODEWEAVE_BODY_BINARY','SPANNERCG_KERNEL','SPANNERCG_NO_DAEMON','SPANNERCG_NO_WATCH','SPANNERCG_WORKERS','NO_COLOR',owned.RECEIPT_VAR}
            graph_env=None;graph_copy=None
            if is_navigation_mixed(profile):
                Q.need(copy==cwd.parent/'codeweave' and copy.resolve(strict=True)==copy,'wrong mixed private CLI path')
                graph_copy=cwd.parent/'graph-query-probe' if cwd.name=='native' else None
                graph_env=GL.environment(cwd,graph_copy)
                Q.need(all(env.get(k)==v for k,v in graph_env.items()) and ('CODEWEAVE_GRAPH_PROBE' in env)==(graph_copy is not None),'wrong mixed graph environment')
                Q.need(not (cwd/GP.COUNT_NAME).exists() and not (cwd/GP.COUNT_NAME).is_symlink(),'graph recorder already exists')
                if graph_copy is not None:
                    Q.need(graph_copy.resolve(strict=True)==graph_copy and L.held_digest(graph_copy,L.PROBE_LIMIT)==mixed_hash(member,stamp),'wrong mixed graph private copy')
                allow.update(graph_env)
            else:Q.need('CODEWEAVE_GRAPH_PROBE' not in env and 'GRAPH_NAV_ASSERTIONS' not in env,'foreign mixed environment')
            scip_env=None;scip_copy=None
            if is_scip_inspection(profile):
                Q.need(copy==cwd.parent/'codeweave' and copy.resolve(strict=True)==copy,'wrong SCIP private CLI path')
                scip_copy=cwd.parent/'scip-inspection-probe' if cwd.name=='native' else None
                scip_env=SL.environment(cwd,scip_copy)
                Q.need(all(env.get(k)==v for k,v in scip_env.items()) and ('CODEWEAVE_SCIP_PROBE' in env)==(scip_copy is not None),'wrong SCIP inspection environment')
                Q.need(not (cwd/SP.COUNT_NAME).exists() and not (cwd/SP.COUNT_NAME).is_symlink(),'SCIP recorder already exists')
                if scip_copy is not None:
                    Q.need(scip_copy.resolve(strict=True)==scip_copy and L.held_digest(scip_copy,L.PROBE_LIMIT)==scip_hash(member,stamp),'wrong SCIP private copy')
                allow.update(scip_env)
            else:Q.need('CODEWEAVE_SCIP_PROBE' not in env and 'SCIP_INSPECTION_ASSERTIONS' not in env,'foreign SCIP inspection environment')
            checkout_env=None
            if is_checkout(profile):
                Q.need(copy==cwd.parent/'codeweave' and copy.resolve(strict=True)==copy,'wrong private checkout archive executable')
                checkout_env=XL.environment(cwd,is_worktree(profile),spec.get("publication_role"))
                Q.need(('P238_PROFILE' in env)==bool(spec.get('publication_role')),'foreign/missing publication environment')
                Q.need(('WORKTREE_SESSION_LOG' in env)==(is_worktree(profile) and cwd.name=='native'),'foreign/missing worktree session environment')
                if 'WORKTREE_SESSION_LOG' in checkout_env:
                    Q.need(not (cwd/WT.SESSION_LOG).exists() and not (cwd/WT.SESSION_LOG).is_symlink(),'worktree session recorder already exists')
                Q.need(all(env.get(k)==v for k,v in checkout_env.items()),'wrong local-only checkout environment')
                Q.need(not (cwd/XP.COUNT_NAME).exists() and not (cwd/XP.COUNT_NAME).is_symlink(),'checkout recorder already exists')
                Q.need(L.read_bytes(cwd/'home/.gitconfig',L.META_LIMIT)==XL.git_config(is_worktree(profile) or is_directory_scope(profile)),'changed private Git config')
                allow.update(checkout_env)
            else:
                Q.need('CHECKOUT_ASSERTIONS' not in env and 'GIT_ALLOW_PROTOCOL' not in env and 'GIT_TERMINAL_PROMPT' not in env and 'WORKTREE_SESSION_LOG' not in env and 'P238_PROFILE' not in env,'foreign checkout environment')
            context_env=None
            if is_context(profile):
                context_env=CL.environment(cwd,context_mode)
                Q.need(all(env.get(k)==v for k,v in context_env.items()),'wrong context recorder/retention environment')
                Q.need(not (cwd/CP.COUNT_NAME).exists() and not (cwd/CP.COUNT_NAME).is_symlink(),'context recorder already exists')
                allow.update(context_env)
            public_mcp_env=None
            if is_public_mcp(profile):
                Q.need(copy==cwd.parent/'codeweave' and copy.resolve(strict=True)==copy,'wrong private public MCP archive')
                public_mcp_env=ML.environment(cwd)
                Q.need(all(env.get(k)==v for k,v in public_mcp_env.items()) and ('PUBLIC_MCP_TRACE' in env)==(cwd.name=='native'),'wrong public MCP recorder environment')
                Q.need(all(not (cwd/n).exists() and not (cwd/n).is_symlink() for n in (MP.COUNT_NAME,MP.TRACE_NAME)),'public MCP recorder already exists')
                allow.update(public_mcp_env)
            else:Q.need('PUBLIC_MCP_TRACE' not in env and 'PUBLIC_MCP_ASSERTIONS' not in env,'foreign public MCP environment')
            env={k:v for k,v in env.items() if k in allow}
            env.update(PATH=str(node.parent)+':/usr/bin:/bin',LC_ALL='C.UTF-8',TZ='UTC',GIT_OPTIONAL_LOCKS='0',DO_NOT_TRACK='1',SPANNERCG_NO_UPDATE_CHECK='1',SPANNERCG_TELEMETRY='0',SPANNERCG_NO_WATCHDOG='1',LLVM_PROFILE_FILE='/dev/null')
            # Logs stay outside the lane directory so fixture directory contents are unchanged.
            out,err=cwd.parent/(cwd.name+'.actual.stdout'),cwd.parent/(cwd.name+'.actual.stderr')
            record={'label':cwd.name,'cwd':str(cwd),'argv':list(map(os.fspath,argv)),copy_key(profile):subject_digest(profile,copy),'ownership':None,'copied_driver_sha256':{k:Q.digest(cwd/k) for k in spec['copies']} if cwd.name=='native' else {},'raw':{}}
            if fixture is not None:record['project_config_fixture']=fixture
            if needs_source_audit(profile):record['source_inventory']=source_inventory(cwd.name,cwd,up)
            if context_env is not None:record['context_environment']={k:env[k] for k in context_env}
            if checkout_env is not None:
                record['checkout_environment']={k:env[k] for k in checkout_env}
                record['checkout_member_path']=str(copy)
            if graph_env is not None:
                record['graph_environment']={k:env[k] for k in graph_env}
                record['copied_member_path']=str(copy)
                if graph_copy is not None:
                    record['copied_graph_probe_sha256']=L.held_digest(graph_copy,L.PROBE_LIMIT)
                    record['copied_graph_probe_path']=str(graph_copy)
            if scip_env is not None:
                record['scip_environment']={k:env[k] for k in scip_env}
                record['scip_member_path']=str(copy)
                if scip_copy is not None:
                    record['copied_scip_probe_sha256']=L.held_digest(scip_copy,L.PROBE_LIMIT)
                    record['copied_scip_probe_path']=str(scip_copy)
            if public_mcp_env is not None:
                record['public_mcp_environment']={k:env[k] for k in public_mcp_env}
                record['public_mcp_member_path']=str(copy)
                record['public_mcp_state_sha256']=Q.digest(cwd/'public-mcp-state.mjs')
            bundle['lanes'].append(record)
            try:
                observed=guard.bounded_control(argv,cwd,env,out,err,timeout)
                record['ownership']=observed
            except Exception as error:
                record['guard_error']=str(error)
                raise
            finally:
                # Preserve actual files even if custody/timeout or lifecycle rejects the lane.
                extra_raw={} if fixture is None else {'fixture.package.json':cwd/'package.json'}
                if fixture is not None and cwd.name=='native':extra_raw.update({'fixture.launcher.cjs':cwd/'dist/bin/codegraph.js','fixture.launcher.package.json':cwd/'dist/bin/package.json'})
                for f,p in {'actual.stdout':out,'actual.stderr':err,**{n:cwd/n for n in ('result.json','esbuild-lifecycle.json','vitest.config.mjs','assertions.mjs')},**extra_raw}.items():
                    if p.is_file():
                        try:record['raw'][f]=blob(p)
                        except (ValueError,OSError) as error:record.setdefault('raw_errors',{})[f]=str(error)
                if is_checkout(profile):
                    try:
                        data=L.read_bytes(cwd/'home/.gitconfig',L.META_LIMIT)
                        Q.need(data==XL.git_config(is_worktree(profile) or is_directory_scope(profile)),'changed private Git config')
                        record['raw']['fixture.gitconfig']={'sha256':Q.sha(data),'base64':base64.b64encode(data).decode()}
                        data=CL.read_counts(cwd/XP.COUNT_NAME)
                        record['raw'][XP.COUNT_NAME]={'sha256':Q.sha(data),'base64':base64.b64encode(data).decode()}
                    except (ValueError,OSError) as error:record.setdefault('raw_errors',{})[XP.COUNT_NAME]=str(error)
                if is_worktree(profile) and cwd.name=='native':
                    try:
                        data=L.read_bytes(cwd/WT.SESSION_LOG,WT.LIMIT)
                        record['raw'][WT.SESSION_LOG]={'sha256':Q.sha(data),'base64':base64.b64encode(data).decode()}
                    except (ValueError,OSError) as error:record.setdefault('raw_errors',{})[WT.SESSION_LOG]=str(error)
                if is_navigation_mixed(profile):
                    try:
                        data=CL.read_counts(cwd/GP.COUNT_NAME)
                        record['raw'][GP.COUNT_NAME]={'sha256':Q.sha(data),'base64':base64.b64encode(data).decode()}
                    except (ValueError,OSError) as error:record.setdefault('raw_errors',{})[GP.COUNT_NAME]=str(error)
                if is_scip_inspection(profile):
                    try:
                        data=CL.read_counts(cwd/SP.COUNT_NAME)
                        record['raw'][SP.COUNT_NAME]={'sha256':Q.sha(data),'base64':base64.b64encode(data).decode()}
                    except (ValueError,OSError) as error:record.setdefault('raw_errors',{})[SP.COUNT_NAME]=str(error)
                if is_context(profile):
                    try:
                        data=CL.read_counts(cwd/CP.COUNT_NAME)
                        record['raw'][CP.COUNT_NAME]={'sha256':Q.sha(data),'base64':base64.b64encode(data).decode()}
                    except (ValueError,OSError) as error:record.setdefault('raw_errors',{})[CP.COUNT_NAME]=str(error)
                if is_public_mcp(profile):
                    try:
                        data=CL.read_counts(cwd/MP.COUNT_NAME)
                        record['raw'][MP.COUNT_NAME]={'sha256':Q.sha(data),'base64':base64.b64encode(data).decode()}
                        data=L.read_bytes(cwd/'public-mcp-state.mjs',L.META_LIMIT)
                        record['raw']['public-mcp-state.mjs']={'sha256':Q.sha(data),'base64':base64.b64encode(data).decode()}
                        if cwd.name=='native':
                            data=ML.read_trace(cwd/MP.TRACE_NAME)
                            record['raw'][MP.TRACE_NAME]={'sha256':Q.sha(data),'base64':base64.b64encode(data).decode()}
                        else:Q.need(not (cwd/MP.TRACE_NAME).exists() and not (cwd/MP.TRACE_NAME).is_symlink(),'foreign reference public MCP trace')
                    except (ValueError,OSError) as error:record.setdefault('raw_errors',{})[MP.COUNT_NAME]=str(error)
            Q.need(not record.get('raw_errors') and subject_digest(profile,copy)==record[copy_key(profile)]==binding_hash(profile,member) and (cwd/'vitest.config.mjs').read_bytes()==config,'lane changed its inputs or evidence unavailable')
            if is_navigation_mixed(profile):
                mixed_fence(profile,graph_exe,member,stamp)
                if graph_copy is not None:
                    Q.need(graph_copy.resolve(strict=True)==graph_copy and L.held_digest(graph_copy,L.PROBE_LIMIT)==record['copied_graph_probe_sha256']==mixed_hash(member,stamp),'changed private graph probe')
            if is_scip_inspection(profile):
                scip_fence(profile,scip_exe,member,stamp)
                if scip_copy is not None:
                    Q.need(scip_copy.resolve(strict=True)==scip_copy and L.held_digest(scip_copy,L.PROBE_LIMIT)==record['copied_scip_probe_sha256']==scip_hash(member,stamp),'changed private SCIP probe')
            for f,h in spec['sources'].items():Q.need(Q.digest(cwd/'__tests__'/(f+'.test.ts'))==h,'changed copied source')
            copied_inputs()
            if needs_source_audit(profile):Q.need(record['source_inventory']==source_inventory(cwd.name,cwd,up),'source inventory changed')
            if fixture is not None:Q.need(config_fixture(cwd,up,cwd.name,spec.get("launcher","project_config/launcher.cjs"))==fixture,'project-config fixture changed')
            cp=subprocess.CompletedProcess(argv,observed['actual_rc'],out.read_bytes(),err.read_bytes())
            return owned.GuardedResult(cp,observed['leader_identity']['pid'],observed['owned_drain'],tuple(observed['adopted']),
                                      'timeout or unverified ownership' if observed['timed_out'] or not observed['ownership_verified'] else None)
        actual=owned.OwnedVitestRunner(upstream=up,node=node,node_sha256=NODE_SHA,execute=execute,authenticate_inputs=fence)
        old_lane=lane.lane
        def guarded(*a,**kw):return old_lane(*a,**kw,vitest_runner=actual)
        lane.lane=guarded
        try:
            if is_navigation_mixed(profile):bundle['report']=runner.run(up,exe,bundle['expected'],profile,graph_exe)
            elif is_scip_inspection(profile):bundle['report']=runner.run(up,exe,bundle['expected'],profile,scip_exe)
            elif is_context(profile):bundle['report']=runner.run(up,exe,bundle['expected'],profile,context_mode)
            elif is_checkout(profile) or is_public_mcp(profile):bundle['report']=runner.run(up,exe,bundle['expected'],profile)
            elif is_graph(profile) or is_route(profile) or is_utility(profile) or is_core(profile) or is_preparse(profile) or is_import_catalog(profile):bundle['report']=runner.run(up,exe,bundle['expected'],profile)
            elif is_probe(profile):bundle['report']=runner.run(up,exe,bundle['expected'])
            else:bundle['report']=runner.run(up,exe)
        finally:lane.lane=old_lane
        bundle['input_after']=fence();guard.require_childless()
        Q.need(bundle['input_before']==bundle['input_after'],'runtime inputs changed')
        bundle['status']='complete'
    except (ValueError,TypeError,KeyError,OSError,RuntimeError,AssertionError,ImportError,subprocess.SubprocessError) as error:
        bundle['error']=str(error)
    return bundle

def noassert(message):
    return bool(re.search(r'no assertions|without any assertions|at least one assertion|expected any number of assertions',message,re.I))

def first_original_frame(messages,*,nested=False):
    if not messages:return None
    component=r"[^/\\:\s()]+"
    relative=((r"(?:"+component+r"/)*") if nested else "")+component+r"\.test\.ts"
    m=re.search(r"^\s*at [^\n]*?(?:file://)?(/[^\s()]*?/__tests__/("+relative+r")):(\d+):(\d+)\)?\s*$",messages[0],re.M)
    return None if m is None else {'path':m[1],'file':m[2],'line':int(m[3]),'column':int(m[4])}


def is_assertion_failure(row):
    message=row.get('failure','')
    return message.startswith('AssertionError:') and not noassert(message)

def eligible_census_declaration(profile,spec,key,site):
    """Keep the original file bucket; admit only the reviewed pure prompt subset."""
    if site is None:return False
    if site.get('bucket')=='local-primary':return True
    if site.get('bucket')!='host-or-policy' or profile!='prompt-intent-shapes':return False
    # The file contains automatic host discovery as well as classifier bodies.
    # Exact profile, manifest and source identity, not a file-level exception.
    reviewed=core_query_shards.profiles()['prompt-intent-shapes']
    source='frontload-hook'
    return (spec==reviewed and key[0]=='__tests__/'+source+'.test.ts' and
            type(key[1]) is int and key[1] in reviewed['sites'][source] and
            site.get('line')==key[1] and site.get('source_sha256')==reviewed['sources'][source] and
            not site.get('dynamic') and isinstance(site.get('full_title'),str) and bool(site['full_title']))


def validate(bundle,*,profile,stamp,member,sites,other,up,exe,reference_build=None,graph_exe=None,scip_exe=None):
    """Return only fully asserted paired declarations, with raw red verdicts unchanged."""
    spec=PROFILES[profile]
    Q.need((set(bundle)&{'member','subject','mixed_subject','scip_subject'})=={binding_key(profile)},'ambiguous archive/probe subject fields')
    Q.need(('mixed_audit' in bundle)==is_navigation_mixed(profile),'foreign/missing mixed audit')
    Q.need(('scip_audit' in bundle)==is_scip_inspection(profile),'foreign/missing SCIP audit')
    Q.need((scip_exe is not None)==is_scip_inspection(profile),'wrong optional SCIP executable')
    Q.need(('checkout_audit' in bundle)==is_checkout(profile),'foreign/missing checkout audit')
    Q.need(('public_mcp_audit' in bundle)==is_public_mcp(profile),'foreign/missing public MCP audit')
    Q.need((graph_exe is not None)==is_navigation_mixed(profile),'wrong optional mixed executable')
    if is_context(profile):Q.need(bundle.get('context_retention')=='default','retained context diagnostic cannot qualify raw pairs')
    else:Q.need('context_retention' not in bundle,'foreign context retention receipt')
    Q.need(bundle['status']=='complete' and bundle['profile']==profile and bundle['stamp']==stamp and bundle[binding_key(profile)]==member,'stale/incomplete runtime attempt')
    found=shutil.which('node');Q.need(found is not None,'Node unavailable')
    node=Path(found).resolve(strict=True)
    if spec.get('requires_reference_build'):Q.need(bundle['reference_build']==reference_build,'different reference build receipt')
    if is_probe(profile) or is_navigation_mixed(profile) or is_scip_inspection(profile) or is_checkout(profile) or is_public_mcp(profile):Q.need(exe.absolute()==exe.resolve(strict=True),'noncanonical transferred probe/archive')
    Q.need(bundle['input_before']==bundle['input_after']==input_fence(profile,up.resolve(),exe.resolve(),stamp,member,node,reference_build,graph_exe=graph_exe,scip_exe=scip_exe),'runtime input fence absent/changed')
    Q.need(bundle['driver_sha256']==driver_hashes(profile,stamp['commit']),'runtime drivers changed')
    expected=bundle['expected'];validate_manifest(profile,expected)
    spans=assertion_spans(profile,up.resolve(),node,expected)
    Q.need(bundle['assertion_spans']==spans,'original matcher spans changed')
    if is_extraction(profile):Q.need(bundle['extraction_audit']==extraction_audit(profile,up.resolve(),node),'original extraction API closure changed')
    if is_route(profile):Q.need(bundle['route_audit']==route_audit(profile,up.resolve(),node),'original route API closure changed')
    if is_utility(profile) or is_preparse(profile):Q.need(bundle['utility_audit']==utility_audit(profile,up.resolve(),node),'original utility API closure changed')
    if is_core(profile):Q.need(bundle['core_audit']==core_audit(profile,up.resolve(),node),'original core API closure changed')
    if is_import_catalog(profile):Q.need(bundle['import_catalog_audit']==import_catalog_audit(profile,up.resolve(),node),'original import catalog API closure changed')
    if is_graph(profile):Q.need(bundle['graph_audit']==graph_audit(profile,up.resolve(),node),'original graph API closure changed')
    if is_context(profile):Q.need(bundle['context_audit']==context_audit(profile,up.resolve(),node),'original context API closure changed')
    if is_navigation_mixed(profile):Q.need(bundle['mixed_audit']==navigation_mixed_audit(profile,up.resolve(),node),'original mixed graph API closure changed')
    if is_scip_inspection(profile):Q.need(bundle['scip_audit']==scip_inspection_audit(profile,up.resolve(),node),'original SCIP inspection API closure changed')
    if is_checkout(profile):Q.need(bundle['checkout_audit']==checkout_audit(profile,up.resolve(),node),'original checkout API closure changed')
    if is_public_mcp(profile):Q.need(bundle['public_mcp_audit']==public_mcp_audit(profile,up.resolve(),node),'original public MCP closure changed')
    by_declaration={(r['file'],r['line']):r['matchers'] for r in spans}
    report=bundle['report'];Q.need(('binary_sha256' if is_probe(profile) else 'probe_sha256') not in report,'ambiguous report subject digests')
    Q.need(report['upstream']==Q.PIN and report[report_key(profile)]==binding_hash(profile,member),'wrong runtime subject/reference')
    if is_extraction(profile):Q.need(report['scope']=='candidate-library-probe (not packaged CLI)' and report['source_sha256']==next(iter(spec['sources'].values())),'wrong library report scope/source')
    if is_route(profile):Q.need(report['scope']=='candidate-route-probe (not packaged CLI or extraction probe)' and report['source_sha256']==spec['sources'],'wrong route report scope/source')
    if is_utility(profile) or is_preparse(profile):Q.need(report['scope']=='candidate-library-probe source utilities (not packaged CLI)' and report['source_sha256']==spec['sources'],'wrong utility report scope/source')
    if is_core(profile):Q.need(report['scope']=='candidate-core-query-probe query syntax and ranking (not packaged CLI)' and report['source_sha256']==spec['sources'],'wrong core report scope/source')
    if is_import_catalog(profile):Q.need(report['scope']==import_catalog_profiles.SCOPE and report['source_sha256']==spec['sources'],'wrong import catalog report scope/source')
    if is_graph(profile):Q.need(report['scope']=='archive-cli; source-driven project graph navigation (not library probe)' and report['source_sha256']==spec['sources'],'wrong graph report scope/source')
    if is_checkout(profile):Q.need(report['scope']==spec['scope'] and report['source_sha256']==spec['sources'],'wrong checkout report scope/source')
    if is_public_mcp(profile):Q.need(report['scope']==MP.SCOPE and report['source_sha256']==spec['sources'],'wrong public MCP raw report scope/source')
    if is_navigation_mixed(profile):Q.need(report.get('graph_probe_sha256')==mixed_hash(member,stamp) and report['scope']==GP.SCOPE and report['source_sha256']==spec['sources'],'wrong mixed graph report scope/source')
    else:Q.need('graph_probe_sha256' not in report,'foreign graph probe digest')
    if is_scip_inspection(profile):Q.need(report.get('scip_probe_sha256')==scip_hash(member,stamp) and report['scope']==SP.SCOPE and report['source_sha256']==spec['sources'],'wrong SCIP inspection report scope/source')
    else:Q.need('scip_probe_sha256' not in report,'foreign SCIP probe digest')
    if is_context(profile):Q.need(report['scope']==CP.SCOPE and report['source_sha256']==spec['sources'] and report['context_retention']=='default','wrong context report scope/source')
    else:Q.need('context_retention' not in report,'foreign context report scope')
    if spec.get('requires_reference_build'):
        Q.need(report['package_sha256']==PACKAGE['package.json'] and report['reference_launcher_sha256']==reference_build['dist_files']['bin/codegraph.js']['sha256'],'wrong reported built reference launcher/package')
    rows=report['cases'];validate_manifest(profile,[Q.signature(r) for r in rows])
    Q.need(sorted(map(canonical,expected))==sorted(canonical(Q.signature(r)) for r in rows),'report substituted source identity')
    owned=load('runtime_validate_owned',V/'portable_bodies/owned_vitest.py')
    base=load('runtime_validate_lane',V/'portable_bodies/run.py');observations={};no_assertions={};frames={};roots={};checkout_refusals={};worktree_refusals={};public_mcp_wire={};public_mcp_refusals={}
    Q.need([r['label'] for r in bundle['lanes']]==['reference','native'],'missing or repeated runtime lanes')
    for record in bundle['lanes']:
        label=record['label'];Q.need(('copied_member_sha256' if is_probe(profile) else 'copied_probe_sha256') not in record,'ambiguous copied subject digests');ob=record['ownership'];raw={k:unblob(v) for k,v in record['raw'].items()}
        Q.need(not record.get('guard_error') and not record.get('raw_errors') and record[copy_key(profile)]==binding_hash(profile,member) and ob['ownership_verified'] is True and ob['timed_out'] is False,'unqualified actual lane')
        Q.need(record['copied_driver_sha256']==({k:bundle['driver_sha256'][v] for k,v in spec['copies'].items()} if label=='native' else {}),'wrong copied driver bytes')
        raw_keys={'actual.stdout','actual.stderr','result.json','esbuild-lifecycle.json','vitest.config.mjs','assertions.mjs'}
        if is_context(profile):raw_keys.add(CP.COUNT_NAME)
        if is_public_mcp(profile):
            raw_keys|={MP.COUNT_NAME,'public-mcp-state.mjs'}
            Q.need(Q.sha(raw['public-mcp-state.mjs'])==bundle['driver_sha256']['quality/public-mcp-state.mjs']==record['public_mcp_state_sha256'],'wrong public MCP recorder state')
            if label=='native':raw_keys.add(MP.TRACE_NAME)
        if is_navigation_mixed(profile):raw_keys.add(GP.COUNT_NAME)
        if is_scip_inspection(profile):raw_keys.add(SP.COUNT_NAME)
        if is_checkout(profile):
            raw_keys|={XP.COUNT_NAME,'fixture.gitconfig'}
            Q.need(raw['fixture.gitconfig']==XL.git_config(is_worktree(profile) or is_directory_scope(profile)),'wrong private Git config receipt')
        if is_worktree(profile) and label=='native':raw_keys.add(WT.SESSION_LOG)
        if spec.get('requires_reference_build'):
            raw_keys.add('fixture.package.json');Q.need(Q.sha(raw['fixture.package.json'])==PACKAGE['package.json'],'wrong raw fixture package')
            fixture={'package_sha256':PACKAGE['package.json']}
            if label=='reference':fixture['reference_dist_link']=str(up.resolve()/'dist')
            else:
                raw_keys|={'fixture.launcher.cjs','fixture.launcher.package.json'}
                Q.need(Q.sha(raw['fixture.launcher.cjs'])==bundle['driver_sha256'][spec.get('launcher','project_config/launcher.cjs')] and raw['fixture.launcher.package.json']==CONFIG_LAUNCHER_PACKAGE,'wrong raw direct launcher')
                fixture.update(launcher_sha256=Q.sha(raw['fixture.launcher.cjs']),launcher_package_sha256=Q.sha(raw['fixture.launcher.package.json']))
            Q.need(record['project_config_fixture']==fixture,'wrong actual config fixture binding')
        Q.need(set(raw)==raw_keys and raw['assertions.mjs']==setup_bytes(profile),'incomplete raw lane')
        argv=record['argv'];root=Path(record['cwd']);roots[label]=root
        Q.need(root.is_absolute() and '..' not in root.parts and root.name==label,'wrong actual lane root')
        mixed_fields={'graph_environment','copied_member_path','copied_graph_probe_path','copied_graph_probe_sha256'}
        if is_navigation_mixed(profile):
            graph_copy=root.parent/'graph-query-probe' if label=='native' else None
            wanted_fields={'graph_environment','copied_member_path'}|({'copied_graph_probe_path','copied_graph_probe_sha256'} if graph_copy is not None else set())
            Q.need(set(record)&mixed_fields==wanted_fields and record['graph_environment']==GL.environment(root,graph_copy) and record['copied_member_path']==str(root.parent/'codeweave'),'wrong actual mixed copies/environment')
            if graph_copy is not None:Q.need(record['copied_graph_probe_path']==str(graph_copy) and record['copied_graph_probe_sha256']==mixed_hash(member,stamp),'wrong actual graph probe copy')
        else:Q.need(not(set(record)&mixed_fields),'foreign mixed copy receipt')
        scip_fields={'scip_environment','scip_member_path','copied_scip_probe_path','copied_scip_probe_sha256'}
        if is_scip_inspection(profile):
            scip_copy=root.parent/'scip-inspection-probe' if label=='native' else None
            wanted_fields={'scip_environment','scip_member_path'}|({'copied_scip_probe_path','copied_scip_probe_sha256'} if scip_copy is not None else set())
            Q.need(set(record)&scip_fields==wanted_fields and record['scip_environment']==SL.environment(root,scip_copy) and record['scip_member_path']==str(root.parent/'codeweave'),'wrong actual SCIP copies/environment')
            if scip_copy is not None:Q.need(record['copied_scip_probe_path']==str(scip_copy) and record['copied_scip_probe_sha256']==scip_hash(member,stamp),'wrong actual SCIP probe copy')
        else:Q.need(not(set(record)&scip_fields),'foreign SCIP copy receipt')
        if is_checkout(profile):
            Q.need(record['checkout_environment']==XL.environment(root,is_worktree(profile),spec.get("publication_role")) and record['checkout_member_path']==str(root.parent/'codeweave'),'wrong actual checkout copy or local-only Git environment')
        else:Q.need('checkout_environment' not in record and 'checkout_member_path' not in record,'foreign checkout receipt')
        if is_public_mcp(profile):
            Q.need(record['public_mcp_environment']==ML.environment(root) and record['public_mcp_member_path']==str(root.parent/'codeweave'),'wrong public MCP private environment/member')
        else:Q.need(not (set(record)&{'public_mcp_environment','public_mcp_member_path','public_mcp_state_sha256'}),'foreign public MCP receipt')
        if is_context(profile):Q.need(record['context_environment']==CL.environment(root,'default'),'wrong actual context environment')
        else:Q.need('context_environment' not in record,'foreign context environment')
        if needs_source_audit(profile):Q.need(record['source_inventory']==({'native_source_absent':True} if label=='native' else {'reference_source_link':str(up.resolve()/'src')}),'wrong source fallback inventory')
        want_argv,want_config=exact_command(profile,label,root,up.resolve(),node,expected)
        config=json.loads(raw['vitest.config.mjs'].decode().removeprefix('export default '))
        Q.need(argv==want_argv and config==want_config,'wrong actual runtime command/config')
        cp=subprocess.CompletedProcess(argv,ob['actual_rc'],raw['actual.stdout'],raw['actual.stderr'])
        result=owned.GuardedResult(cp,ob['leader_identity']['pid'],ob['owned_drain'],tuple(ob['adopted']),None)
        owned.validate_lifecycle(raw['esbuild-lifecycle.json'],up.resolve()/'node_modules/@esbuild/linux-x64/bin/esbuild',result)
        reporter=json.loads(raw['result.json'])
        Q.need(sorted(suite['name'] for suite in reporter['testResults'])==sorted(str(root/'__tests__'/(f+'.test.ts')) for f in spec['sources']),'wrong raw reporter suite path')
        suite_root=root/'__tests__' if spec.get('exact_nested_paths') else None
        def suite_key(suite):return base.suite_file(suite,tuple(spec['sources']),suite_root)
        observations[label]=base.checked_cases(reporter,cp.returncode,(cp.stderr+cp.stdout).decode(errors='replace'),root.parent,spec['count'],tuple(spec['sources']),suite_root=suite_root)
        if is_context(profile):observations[label]=CL.augment(observations[label],raw[CP.COUNT_NAME],expected)
        if is_navigation_mixed(profile):observations[label]=GL.augment(observations[label],raw[GP.COUNT_NAME],expected)
        if is_scip_inspection(profile):observations[label]=SL.augment(observations[label],raw[SP.COUNT_NAME],expected)
        if is_checkout(profile):
            observations[label]=XL.augment(observations[label],raw[XP.COUNT_NAME],expected)
            # Do not use the shortened first-line summary: an original matcher
            # can catch an adapter error, and later raw messages can carry it.
            checkout_refusals[label]={(suite_key(suite),case['fullName']):reason
                for suite in reporter['testResults'] for case in suite['assertionResults']
                if (reason:=XL.refusal_reason(case.get('failureMessages',[]))) is not None}
        if is_worktree(profile) and label=='native':
            worktree_refusals=WT.classify(raw[WT.SESSION_LOG],root,expected,observations[label])
        if is_public_mcp(profile):
            observations[label]=ML.augment(observations[label],raw[MP.COUNT_NAME],expected)
            public_mcp_refusals[label]={(suite_key(suite),case['fullName'])
                for suite in reporter['testResults'] for case in suite['assertionResults']
                if any('BROKEN_PUBLIC_MCP_TRANSPORT' in m for m in case.get('failureMessages',[]))}
            if label=='native':
                public_mcp_wire=ML.trace(raw[MP.TRACE_NAME],expected,root)
                observations[label]={k:dict(v,observed_public_session=k[1] in public_mcp_wire) for k,v in observations[label].items()}
        no_assertions[label]={(suite_key(suite),case['fullName']) for suite in reporter['testResults'] for case in suite['assertionResults']
                              if any(noassert(m) for m in case.get('failureMessages',[]))}
        frames[label]={(suite_key(suite),case['fullName']):first_original_frame(case.get('failureMessages',[]),nested=bool(suite_root))
                       for suite in reporter['testResults'] for case in suite['assertionResults'] if case['status']=='failed'}
    if profile=='receiver':
        binder=load('runtime_receiver_binder',V/'resolution_bodies/run.py')
        rebuilt=binder.bind(expected,observations['reference'],observations['native'])
    elif 'sites' in spec:
        rebuilt=[dict(**row,reference=observations['reference'][row['file'],row['title']],rust=observations['native'][row['file'],row['title']]) for row in expected]
    else:
        rebuilt=[]
        for row in expected:
            k=row['file'],row['title'];nat=dict(observations['native'][k]);nat['phase']='body_asserted' if nat['status']=='passed' else ('native_extraction_refused' if 'snapshot unchanged on error' in nat.get('failure','') else 'body_assertion_failed')
            rebuilt.append(dict(**row,reference=observations['reference'][k],rust=nat))
    Q.need(rebuilt==rows,'raw reporter reconstruction does not reproduce comparator report')
    groups=defaultdict(list)
    for row in rows:
        name=(row['file'],row['title']);key=('__tests__/'+row['file'],row['line']);site=sites.get(key)
        Q.need(eligible_census_declaration(profile,spec,key,site) and key not in other,'unknown/provider/overlapping declaration')
        Q.need(site['source_sha256']==spec['sources'][row['file'].removesuffix('.test.ts')],'wrong source bytes in census')
        Q.need(site.get('dynamic') is True if row.get('parameter_id') is not None else site.get('full_title')==row['title'],'wrong runtime title in census')
        ref,nat=observations['reference'][name],observations['native'][name]
        for expected_row,actual in [(row['reference'],ref),(row['rust'],nat)]:
            Q.need({k:v for k,v in expected_row.items() if k!='phase'}==actual,'reported result differs from real Vitest output')
        ref_phase=row['reference'].get('phase')
        native_phase=row['rust'].get('phase')
        frame=frames['native'].get(name)
        at_matcher=frame is not None and frame['path']==str(roots['native']/'__tests__'/row['file']) and frame['file']==row['file'] and matcher_frame(frame,by_declaration[name[0],row['line']])
        unsupported=spec.get('unsupported_contracts',{}).get((row['file'],row['line']))
        if is_graph(profile):
            marker='UNQUALIFIED_SECOND_RESOLUTION_STATS'
            Q.need(marker not in ref.get('failure','') and (marker not in nat.get('failure','') or (row['file'],row['line'])==('resolution.test.ts',962) and unsupported is not None),'unexpected second-pass refusal')

        accepted_phase=(None,'body_asserted') if 'sites' in spec else ('body_asserted',)
        red_phase=(None,'body_assertion_failed') if 'sites' in spec else ('body_assertion_failed',)
        if is_context(profile) and (ref['observed_assertion_calls']==0 or nat['observed_assertion_calls']==0):
            unsupported='zero observed context assertion calls'
        if is_navigation_mixed(profile) and (ref['observed_assertion_calls']==0 or nat['observed_assertion_calls']==0):
            unsupported='zero observed mixed graph assertion calls'
        if is_scip_inspection(profile) and (ref['observed_assertion_calls']==0 or nat['observed_assertion_calls']==0):
            unsupported=unsupported or 'zero observed SCIP inspection assertion calls'
        if is_checkout(profile) and (ref['observed_body_assertion_calls']==0 or nat['observed_body_assertion_calls']==0):
            unsupported='zero observed checkout body assertion calls (including setup-only)'
        if spec.get('publication_role'):
            # These exact audited straight-line bodies have no helper or hook
            # assertions. A passing reporter must observe every pinned site.
            # Actual early matcher reds may legitimately execute fewer sites.
            if any(actual['status']=='passed' and actual['observed_body_assertion_calls']!=row['expect_sites']
                   for actual in (ref,nat)):
                unsupported=unsupported or 'incomplete observed publication assertions in passing body'
        if is_checkout(profile):
            refusal=checkout_refusals['reference'].get(name) or checkout_refusals['native'].get(name)
            if refusal is not None:unsupported=refusal
        if is_worktree(profile) and name in worktree_refusals:
            unsupported=worktree_refusals[name]
        if is_public_mcp(profile):
            reason=ML.qualification(row,ref,nat,public_mcp_wire.get(name[1]))
            if any(name in values for values in public_mcp_refusals.values()):reason='unqualified public MCP transport'
            if reason is not None:unsupported=reason
        qualified=unsupported is None and ref['status']=='passed' and ref_phase in (None,'body_asserted') and not any(name in n for n in no_assertions.values()) and (
            nat['status']=='passed' and native_phase in accepted_phase or
            nat['status']=='failed' and native_phase in red_phase and is_assertion_failure(nat)
            and at_matcher and (profile!='receiver' or nat.get('first_source_frame')=={k:frame[k] for k in ('file','line','column')}))
        groups[key].append(dict(runtime_title=row['title'],parameter_id=row.get('parameter_id'),parameter_origin=row.get('parameter_origin'),expect_sites=row['expect_sites'],reference=ref['status'],native_raw=nat['status'],reference_outcome=row['reference'],native_outcome=row['rust'],native_first_original_frame=frame,assertion_qualified=qualified,**({'qualification_reason':unsupported} if unsupported else {})))
    accepted={};unqualified={}
    for k,g in groups.items():
        if not all(x['assertion_qualified'] for x in g):unqualified[k]=g;continue
        accepted[k]={'profile':profile+('-runtime-archive-scip-probe' if is_scip_inspection(profile) else '-runtime-archive-graph-probe' if is_navigation_mixed(profile) else '-runtime-import-catalog-probe' if is_import_catalog(profile) else '-runtime-core-query-probe' if is_core(profile) else ('-runtime-route-probe' if is_route(profile) else ('-runtime-library-probe' if (is_extraction(profile) or is_utility(profile) or is_preparse(profile)) else '-runtime-archive'))),'reference':'passed','native_raw':'passed' if all(x['native_raw']=='passed' for x in g) else 'failed','invocations':g}
    return accepted,unqualified


def collect(up,exe,member,stamp,sites,observed,reference_build=None,*,probe=False,route=False,utility=False,core=False,preparse=False,synthesis=False,context=False,mixed=False,directory_scope=False,checkout_sync=False,worktree=False,public_mcp=False,import_catalog=False,scip_inspection=False,graph_exe=None,scip_exe=None,checkpoint=None):
    """Independent cohorts retain previous accepted rows and each rejection."""
    Q.need(sum((probe,route,utility,core,preparse,synthesis,context,mixed,directory_scope,checkout_sync,worktree,public_mcp,import_catalog,scip_inspection))<=1,"ambiguous probe role")
    Q.need((scip_exe is not None)==scip_inspection,'wrong SCIP collector executable')
    observed=dict(observed);bundles={}
    for profile in PROFILES:
        if scip_inspection:
            if not is_scip_inspection(profile):continue
        elif import_catalog:
            if not is_import_catalog(profile):continue
        elif public_mcp:
            if not is_public_mcp(profile):continue
        elif worktree:
            if not is_worktree(profile):continue
        elif directory_scope:
            if not is_directory_scope(profile):continue
        elif checkout_sync:
            if not is_checkout_sync(profile):continue
        elif mixed:
            if not is_navigation_mixed(profile):continue
        elif context:
            if not is_context(profile):continue
        elif synthesis:
            if not is_synthesis(profile):continue
        elif preparse:
            if not is_preparse(profile):continue
        elif core:
            if not is_core(profile):continue
        elif utility:
            if not is_utility(profile):continue
        elif route:
            if not is_route(profile):continue
        elif probe:
            if not is_extraction(profile):continue
        elif is_probe(profile) or is_synthesis(profile) or is_context(profile) or is_navigation_mixed(profile) or is_scip_inspection(profile) or is_checkout(profile) or is_public_mcp(profile):continue
        try:
            bundle=measure(profile,up,exe,member,stamp,reference_build,**({'graph_exe':graph_exe} if mixed else {'scip_exe':scip_exe} if scip_inspection else {}))
        except Exception as error:
            bundle={'profile':profile,'stamp':stamp,binding_key(profile):member,'status':'rejected','lanes':[],'error':str(error)}
        bundles[profile]=bundle
        try:
            extra,excluded=validate(bundle,profile=profile,stamp=stamp,member=member,sites=sites,other=observed,up=up,exe=exe,reference_build=reference_build,**({'graph_exe':graph_exe} if mixed else {'scip_exe':scip_exe} if scip_inspection else {}))
        except Exception as error:
            bundle['qualification_error']=str(error)
        else:
            bundle['unqualified_declarations']=[{'file':k[0],'line':k[1],'invocations':v} for k,v in sorted(excluded.items())]
            observed.update(extra)
        if checkpoint is not None:checkpoint(observed,bundles)
    return observed,bundles

def collect_probe(up,exe,subject,stamp,sites,observed,checkpoint=None):
    return collect(up,exe,subject,stamp,sites,observed,probe=True,checkpoint=checkpoint)

def collect_route(up,exe,subject,stamp,sites,observed,checkpoint=None):
    return collect(up,exe,subject,stamp,sites,observed,route=True,checkpoint=checkpoint)

def collect_utility(up,exe,subject,stamp,sites,observed,checkpoint=None):
    return collect(up,exe,subject,stamp,sites,observed,utility=True,checkpoint=checkpoint)

def collect_core(up,exe,subject,stamp,sites,observed,checkpoint=None):
    return collect(up,exe,subject,stamp,sites,observed,core=True,checkpoint=checkpoint)

def collect_preparse(up,exe,subject,stamp,sites,observed,checkpoint=None):
    return collect(up,exe,subject,stamp,sites,observed,preparse=True,checkpoint=checkpoint)

def collect_synthesis(up,exe,member,stamp,sites,observed,reference_build=None,checkpoint=None):
    return collect(up,exe,member,stamp,sites,observed,reference_build,synthesis=True,checkpoint=checkpoint)

def collect_context(up,exe,member,stamp,sites,observed,checkpoint=None):
    return collect(up,exe,member,stamp,sites,observed,context=True,checkpoint=checkpoint)

def collect_mixed(up,exe,member,stamp,sites,observed,*,graph_exe=None,checkpoint=None):
    return collect(up,exe,member,stamp,sites,observed,mixed=True,graph_exe=graph_exe,checkpoint=checkpoint)

def collect_directory_scope(up,exe,member,stamp,sites,observed,checkpoint=None):
    return collect(up,exe,member,stamp,sites,observed,directory_scope=True,checkpoint=checkpoint)

def collect_checkout_sync(up,exe,member,stamp,sites,observed,checkpoint=None,reference_build=None):
    return collect(up,exe,member,stamp,sites,observed,reference_build,checkout_sync=True,checkpoint=checkpoint)

def collect_worktree(up,exe,member,stamp,sites,observed,checkpoint=None):
    return collect(up,exe,member,stamp,sites,observed,worktree=True,checkpoint=checkpoint)


def collect_public_mcp(up,exe,member,stamp,sites,observed,checkpoint=None):
    return collect(up,exe,member,stamp,sites,observed,public_mcp=True,checkpoint=checkpoint)


def collect_import_catalog(up,exe,subject,stamp,sites,observed,checkpoint=None):
    return collect(up,exe,subject,stamp,sites,observed,import_catalog=True,checkpoint=checkpoint)

def collect_scip_inspection(up,exe,member,stamp,sites,observed,*,scip_exe=None,checkpoint=None):
    return collect(up,exe,member,stamp,sites,observed,scip_inspection=True,scip_exe=scip_exe,checkpoint=checkpoint)
