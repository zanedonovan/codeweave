#!/usr/bin/env python3
"""Focused mutation testing of synthetic, offline fixtures. No in-place mutations to the real checkout.
User supplies a new scratch clone path or an already approved disposable marker file; compile errors,
timeouts, missing mutation anchors and surviving mutants are reported separately, never counted as killed."""
import argparse,hashlib,json,os,re,subprocess
from pathlib import Path
C='crates/core/src/';I='crates/indexer/src/';S='crates/cli/src/'
# Exact small fault injections; do not make real installations less secure.
MUT=[
('publish/stale-revision',C+'store.rs',r'actual\.as_deref\(\) == expected','actual.as_deref() != expected','cg-core'),
('scope/ambiguous-scip-out',C+'graph.rs',r'count\(\*\) FROM node t WHERE t\.scip=r\.scip\)=1','count(*) FROM node t WHERE t.scip=r.scip)>=1','cg-core'),
('scope/ambiguous-scip-in',C+'graph.rs',r'count\(\*\) FROM node t WHERE t\.scip=def\.scip\)=1','count(*) FROM node t WHERE t.scip=def.scip)>=1','cg-core'),
('search/max-results',C+'source_text.rs',r'if hits\.len\(\) == s\.limit \{','if hits.len() > s.limit {','cg-core'),
('search/retained-migration',C+'source_text.rs',r'WHERE source IS NOT NULL ORDER BY repo,path','WHERE 0 AND source IS NOT NULL ORDER BY repo,path','cg-core'),
('publication/partial-scip',I+'lib.rs',r'if lost != 0 \{','if lost > 1 {','cg-indexer'),
('privacy/retention',I+'lib.rs',r'if !o\.store_source \{','if o.store_source {','cg-indexer'),
('scip/reads-versus-call',I+'go_invocations.rs',r'symbol\.ends_with\("\)\."\) && self\.0\.contains','!symbol.ends_with(").") && self.0.contains','cg-indexer'),
('config/oversized',I+'corpus.rs',r'e\.metadata\(\)\?\.len\(\) > SOURCE_LIMIT','e.metadata()?.len() > SOURCE_LIMIT * 2','cg-indexer'),
('config/embedded-repo-whitelist',I+'corpus.rs',r'has_includes: !cfg\.include\.is_empty\(\) \|\| !cfg\.include_ignored\.is_empty\(\)','has_includes: !cfg.include.is_empty()','cg-indexer'),
('http/invalid-bearer',S+'http.rs',r'if\s+!token\.is_some_and\(\|s\|\s*bool::from\(s\.as_bytes\(\)\.ct_eq\(&(?:st\.)?secret\)\)\)\s*\{','if token.is_some_and(|_| true) {','spannercg'),
('http/no-cookie-origin',S+'http.rs',r'if h\.contains_key\(header::ORIGIN\) \{','if h.contains_key(header::IF_MATCH) {','spannercg'),
]
def current_cases():
    # Keep the original suite reproducible; new versions' guards have different shapes.
    return MUT[:9]+[
        ('config/embedded-repo-whitelist',I+'corpus.rs',r'discovery\.configured = !cfg\.include_ignored\.is_empty\(\);','discovery.configured = false;','cg-indexer'),
        ('http/invalid-bearer',S+'http.rs',r'\|\| !token\.is_some_and\(\|s\| bool::from\(s\.as_bytes\(\)\.ct_eq\(&secret\)\)\)','|| token.is_some_and(|_| true)','spannercg'),
        MUT[-1],
        ('lifecycle/foreign-client-entry',S+'lifecycle/config.rs',r'serde_json::from_str::<Value>\(old.get\(\)\)\? == entry','true','spannercg'),
        ('lifecycle/exclusive-writer',S+'lifecycle.rs',r'f\.try_lock\(\)\n *\.context\("writer busy: another cooperating writer or daemon owns this graph"\)\?;', 'let _ = &f;', 'spannercg'),
        ('publish/stale-provenance',C+'store.rs',r'FROM repo WHERE id=\?1 AND revision=\?2 ON CONFLICT\(repo\)', 'FROM repo WHERE id=?1 AND ?2 IS NOT NULL ON CONFLICT(repo)','cg-core'),
        ('sdk/sql-cancel',C+'query_cancel.rs',r'self\.db\.progress_handler\(512, Some\(stop\)\);','self.db.progress_handler(0, Some(stop));','cg-core'),
        ('scip/ambiguous-suffix',I+'overlay/suffix.rs',r'matches\.next\(\)\.is_none\(\)\.then_some\(\*v\)','Some(*v)','cg-indexer'),
        ('graph/frontier-lookahead',C+'affected.rs',r'if index == scan_limit \{','if index > scan_limit {','cg-core'),
        ('lifecycle/filter-sensitive-git',S+'lifecycle/git.rs',r's\.code\(\) == Some\(1\)','s.code()==Some(0)','spannercg'),
    ]
# Current suite runs focused actual binaries first; any surviving fault gets the
# full package suite before it is called survived.
TARGETS={
    "publish/stale-revision":"graph_store", "scope/ambiguous-scip-out":"graph_store",
    "scope/ambiguous-scip-in":"graph_store", "search/max-results":"source_search",
    "search/retained-migration":"source_search", "publication/partial-scip":"workflow",
    "privacy/retention":"workflow", "scip/reads-versus-call":"workflow",
    "config/oversized":"corpus_bounds", "config/embedded-repo-whitelist":"workflow",
    "http/invalid-bearer":"lib", "http/no-cookie-origin":"lib",
    "lifecycle/foreign-client-entry":"lifecycle", "lifecycle/exclusive-writer":"lifecycle",
    "publish/stale-provenance":"graph_store", "sdk/sql-cancel":"lib",
    "scip/ambiguous-suffix":"lib", "graph/frontier-lookahead":"coverage_edges",
    "lifecycle/filter-sensitive-git":"lifecycle",
}
def gh(*args):return subprocess.check_output(['git',*args],text=True).strip()
def run(root,work,revision,timeout,out,existing,suite):
    cases=MUT if suite=="baseline" else current_cases()
    root=root.resolve();work=work.resolve()
    if work==root or root in work.parents or work in root.parents:raise ValueError('mutation scratch must be separate from source')
    if not existing:
        if work.exists():raise ValueError('scratch path must not exist')
        subprocess.run(['git','clone','--quiet','--local',root,work],check=True)
        subprocess.run(['git','-C',work,'checkout','--quiet','--detach',revision],check=True)
    if gh('-C',work,'rev-parse','HEAD')!=gh('-C',root,'rev-parse',revision):raise ValueError('worktree is not requested commit')
    if gh('-C',work,'status','--porcelain'):raise ValueError('scratch is dirty')
    env=dict(os.environ,CARGO_BUILD_JOBS=os.environ.get('CARGO_BUILD_JOBS','1'))
    log=[]
    def execute(pkg,targets=()):
        extra=[]
        for t in sorted(set(targets)):
            extra+=['--lib'] if t=='lib' else ['--test',t]
        cmd=['cargo','test','--locked','--offline','-p',pkg,*(extra or ['--lib','--tests'])]
        try:
            r=subprocess.run(cmd,cwd=work,capture_output=True,timeout=timeout,env=env)
        except subprocess.TimeoutExpired:return 'timeout',[]
        raw=(r.stdout+r.stderr).decode(errors='replace')
        if r.returncode==0:return 'survived',[]
        failed=re.findall(r'^test (.+?) \.\.\. FAILED$',raw,re.M)
        return ('killed',failed) if failed else ('unviable',[s for s in raw.splitlines() if s.startswith('error')][:3])
    for pkg in sorted(set(m[-1] for m in cases)):
        selected=[TARGETS[m[0]] for m in cases if m[-1]==pkg] if suite=='current' else []
        state,detail=execute(pkg,selected)
        if state!='survived':raise RuntimeError(('baseline_not_green',pkg,state,detail))
    for name,file,pattern,replacement,pkg in cases:
        path=work/file
        if not path.exists():log.append({'mutation':name,'state':'not_applicable'});continue
        before=path.read_text();after,n=re.subn(pattern,lambda m:replacement,before)
        if n!=1:
            log.append({'mutation':name,'state':'not_applicable','matched':n});continue
        try:
            path.write_text(after)
            targets=[TARGETS[name]] if suite=='current' else []
            state,failed=execute(pkg,targets)
            if targets and state=='survived':state,failed=execute(pkg);targets+=['full package fallback']
            log.append({'mutation':name,'file':file,'state':state,'test_targets':targets or ['lib and all tests'],'failing_tests':failed})
        finally:path.write_text(before)
        print(name,log[-1]['state'],flush=True)
    result={'suite':suite,'commit':gh('-C',work,'rev-parse','HEAD'),'method':'preselected focused faults, one applied at a time in a disposable clean clone, green baseline required; cargo test --locked --offline by package: current suite runs named target(s) then all lib+tests for survivors; compilation failures/timeout are not kills; not a whole-program mutation score','per_mutation_timeout_seconds':timeout,'states':{state:sum(x['state']==state for x in log) for state in ['killed','survived','timeout','unviable','not_applicable']},'results':log}
    out.write_text(json.dumps(result,indent=2)+'\n')
def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--root',required=True,type=Path);p.add_argument('--work',required=True,type=Path);p.add_argument('--revision',required=True);p.add_argument('--timeout',type=int,default=300);p.add_argument('--output',type=Path,required=True);p.add_argument('--reuse-disposable-clean-clone',action='store_true');p.add_argument('--suite',choices=['baseline','current'],default='baseline');a=p.parse_args()
    run(a.root,a.work,a.revision,a.timeout,a.output,a.reuse_disposable_clean_clone,a.suite)
if __name__=='__main__':main()
