"""Recompute the bounded candidate measurements, inventory the rest, and block stable.

There is deliberately no "allow" input. A complete independently reviewed runner
for remaining declarations, parameter rows, target conditions and assertionless
tests does not exist. Source audit flags are never credited as executions.
"""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import fresh_sync
import fresh_navigation
import fresh_runtime_matrix
import library_probe
import route_probe
import core_query_probe
import import_catalog_probe
import scip_inspection_probe
import graph_navigation_probe
import body_controls
import body_dialect
import whole_body as Q

HERE=Path(__file__).resolve().parent
AUDIT=HERE.parent/'scope_audit'
sys.path.insert(0,str(AUDIT))
import verify as scope_audit

def read(path):
    def unique(pairs):
        obj={}
        for k,v in pairs:
            Q.need(k not in obj,'duplicate JSON field: '+k)
            obj[k]=v
        return obj
    Q.need(path.is_file() and not path.is_symlink(),'missing regular evidence file: '+path.name)
    return json.loads(path.read_bytes(),object_pairs_hook=unique)

def census(up):
    ledger=AUDIT/'ledger.json'
    scope_audit.verify(up,ledger)
    data=read(ledger)['files']
    sites=json.loads(subprocess.check_output(['node',HERE/'test_declarations.cjs',up,'--all-static-titles']))
    filename='__tests__/db-reopen-on-replace.test.ts'
    extras=json.loads(subprocess.check_output(['node',HERE.parent/'reopen_bodies/sites.cjs',up],input=(up/filename).read_bytes()))
    bysite={}
    for path,rows in sites.items():
        for r in rows:
            key=path,r['line']
            Q.need(key not in bysite,'duplicate ordinary source identity')
            bysite[key]={**r,'bucket':data[path]['bucket'],'source_sha256':data[path]['source_sha256']}
    Q.need(len(bysite)==2915,'original source inventory drifted')
    aliases={(r['line'],r['gate']) for r in extras if r['gate']!='it'}
    Q.need(aliases=={(56,'posixOnly'),(64,'posixOnly'),(70,'windowsOnly'),(88,'posixOnly'),(119,'posixOnly')},'changed platform alias set')
    for r in extras:
        if r['gate']=='it':continue
        key=filename,r['line'];Q.need(key not in bysite,'repeated platform alias')
        bysite[key]={**r,'bucket':data[filename]['bucket'],'source_sha256':data[filename]['source_sha256']}
    Q.need(len(bysite)==2920 and len(data)==227,'changed recognized universe')
    return bysite

def verify_stamp(stamp,commit,run,attempt):
    Q.need(re.fullmatch(r'[0-9a-f]{40}',commit) and all(re.fullmatch(r'[1-9][0-9]*',str(i)) for i in [run,attempt]),'invalid immutable candidate identity')
    Q.need(stamp=={'repository':'zanedonovan/codeweave','commit':commit,'upstream':Q.PIN,
                   'run_id':str(run),'run_attempt':str(attempt)},'not the same exact candidate workflow attempt')

def partial(folder,up,commit,member,run,attempt,linux_qa=False):
    verify_stamp(read(folder/'candidate-run.json'),commit,run,attempt)
    prov=read(folder/'provenance.json')
    qualification_ok=(prov.get('qualification')==Q.QA_SCOPE and member.get('scope')==Q.QA_SCOPE) if linux_qa else ('qualification' not in prov and 'scope' not in member)
    Q.need(qualification_ok and prov['candidate_commit']==commit and prov['release_member']==member and
           prov['cli_sha256']==member['member_sha256'],'subset not measured on exact packaged executable')
    Q.need(prov['cargo_lock_sha256']==Q.digest(Q.ROOT/'Cargo.lock') and prov['probe_source_sha256']==Q.digest(Q.ROOT/'crates/extract/examples/portable_body_probe.rs') and
           prov['runners_sha256']==Q.runner_hashes(),'probe source, dependencies or adapter mismatch')
    Q.need(prov['candidate_source_objects']=={p:Q.git(Q.ROOT,'rev-parse',commit+':'+p).decode() for p in ('Cargo.toml','Cargo.lock','crates/extract','crates/kernel','crates/core')},'wrong source object for native probe')
    reports={k:read(folder/(k+'.json')) for k in Q.COUNTS}
    raw=Q.decide(reports,read(folder/'runner-exits.json'),prov)
    Q.need(raw==read(folder/'raw.json'),'raw 335 observations do not reproduce the submitted decision')
    qualified=body_dialect.apply(body_controls.apply(raw,read(folder/'compiler-public-controls.json')),read(folder/'scala-dialect-controls.json'))
    qualified['selected_source_semantics_pass']=qualified['release_gate_pass']
    if linux_qa:qualified['release_gate_pass']=False
    Q.need(qualified==read(folder/'decision.json'),'mismatched subset adjudication')
    return reports,qualified

def link(sites,reports):
    observed={}
    for mode,report in reports.items():
        for row in report['cases']:
            path='__tests__/'+row['file'].removeprefix('__tests__/')
            title=row.get('title',row.get('test'))
            if 'line' in row:
                key=path,row['line']
                Q.need(key in sites and title==sites[key].get('full_title'),'unknown declaration or wrong source title')
            else:
                ids=[k for k,v in sites.items() if k[0]==path and v.get('full_title')==title]
                Q.need(len(ids)==1,'ambiguous original runtime title');key=ids[0]
            Q.need(key not in observed,'cannot credit the same site twice')
            observed[key]={'profile':mode,'runtime_title':title,'reference':row['reference']['status'],'native_raw':row['rust']['status']}
    return observed

def report(sites,observed):
    rows=[];histogram=Counter()
    for (path,line),site in sorted(sites.items()):
        linked=observed.get((path,line))
        if linked: state='bounded-paired-body'
        elif site['bucket']=='provider-operation':state='provider-outside-local-no-credit'
        else:state='no-current-accepted-pair-in-release-runner'
        histogram[state]+=1
        rows.append(dict(file=path,line=line,source_sha256=site['source_sha256'],title=site['title'],bucket=site['bucket'],status=state,measurement=linked))
    subject_counts={k:{'paired':0,'raw_green':0,'raw_red':0} for k in ('candidate-library-probe','candidate-route-probe','candidate-core-query-probe','mixed-archive-graph-probe','packaged-cli','candidate-import-catalog-probe','mixed-archive-scip-probe')}
    for row in rows:
        m=row['measurement']
        if m is None:continue
        key='mixed-archive-scip-probe' if m['profile'].endswith('-runtime-archive-scip-probe') else 'candidate-import-catalog-probe' if m['profile'].endswith('-runtime-import-catalog-probe') else 'mixed-archive-graph-probe' if m['profile'].endswith('-runtime-archive-graph-probe') else ('candidate-core-query-probe' if m['profile'].endswith('-runtime-core-query-probe') else ('candidate-route-probe' if m['profile'].endswith('-runtime-route-probe') else ('candidate-library-probe' if m['profile'] in Q.LIB or m['profile'].endswith('-runtime-library-probe') else 'packaged-cli')))
        v=subject_counts[key];v['paired']+=1;v['raw_green' if m['native_raw']=='passed' else 'raw_red']+=1
    Q.need(sum(v['paired'] for v in subject_counts.values())==len(observed),'subject census disagreement')
    # Do NOT turn an empty remainder into approval: per-declaration equality cannot
    # certify unenumerated parameter values, platform branches or source-only bodies.
    return dict(release_gate_pass=False,counts=dict(histogram),declared_sites=len(rows),sites=rows,subject_counts=subject_counts,
                blockers=['Complete current-run local invocation matrix, assertion execution and independently reviewed disposition for every remaining applicable case are not implemented.',
                'Missing, skipped, unasserted, unknown, mixed, source-only or presentation-only observations cannot be used as evidence of full local parity.'])

def reference_build_input(path,rc,result):
    """Retain an actual rejected build without granting dist-dependent credit."""
    result['reference_build_launcher_rc']=rc
    try:
        Q.need(path is not None,'missing fresh reference build receipt')
        receipt=read(path)
        if type(rc) is not int or rc!=0 or not isinstance(receipt,dict) or receipt.get('status')!='complete':
            result['rejected_reference_build']=receipt
            raise ValueError('reference build launcher did not complete successfully')
        return receipt
    except (ValueError,TypeError,KeyError,OSError) as error:
        result['reference_build_error']=str(error)
        return None


def collect_local_shards(up,binary,binding,stamp,sites,pairs,result):
    """Fresh independent cohorts cannot consume or erase another cohort's proof."""
    observed=dict(pairs)
    failures=(ValueError,TypeError,KeyError,OSError,RuntimeError,AssertionError,subprocess.SubprocessError)
    try:
        bundle=fresh_sync.measure(up,binary,binding,stamp)
        result['fresh_sync_workspace']=bundle
        extra=fresh_sync.validate(bundle,stamp=stamp,member=binding,sites=sites,other=observed)
        updated=observed|extra
        new_report=report(sites,updated)
        observed=updated;result.update(new_report);result['bounded_paired_declarations']=len(observed)
    except failures as error:
        result['fresh_sync_workspace_error']=str(error)
    try:
        navigation=fresh_navigation.measure(up,binary,binding,stamp)
        result['fresh_navigation']=navigation
        nav_pairs=fresh_navigation.validate(navigation,stamp=stamp,member=binding,sites=sites,other=observed)
        counts={'declarations':len(nav_pairs),'invocations':sum(len(v['invocations']) for v in nav_pairs.values()),'native_raw_pass':sum(r['native']['status']=='passed' for r in navigation['report']['cases'])}
        updated=observed|nav_pairs
        new_report=report(sites,updated)
        observed=updated;result['navigation_counts']=counts
        result.update(new_report);result['bounded_paired_declarations']=len(observed)
    except failures as error:
        result['fresh_navigation_error']=str(error)
    return observed


def save_checkpoint(path,result):
    temp=path.with_name(path.name+'.tmp')
    temp.write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n')
    os.replace(temp,path)

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for k in ['upstream','archive','checksums','binary','subset','out']:p.add_argument('--'+k,type=Path,required=True)
    for k in ['commit','run-id','attempt']:p.add_argument('--'+k,required=True)
    p.add_argument('--reference-build',type=Path,help='Fresh build receipt for dist-dependent cohort; missing rejects that cohort')
    p.add_argument('--reference-build-rc',type=int,help='Actual build-receipt launcher exit code; nonzero or absent rejects only this cohort')
    p.add_argument('--linux-qa',action='store_true',help='Explicit one-target Linux reference QA binding; never release')
    a=p.parse_args();result={'release_gate_pass':False,'candidate':a.commit,'upstream':Q.PIN,'run_id':a.run_id,'attempt':a.attempt}
    try:
        Q.clean_revision(Q.ROOT,a.commit);Q.clean_revision(a.upstream,Q.PIN);Q.source_hashes(a.upstream)
        sites=census(a.upstream)
        result.update(report(sites,{}))
        binding=(Q.bind_linux_qa_archive(a.archive,a.checksums,a.binary,a.commit,a.run_id,a.attempt) if a.linux_qa else Q.bind_archive(a.archive,a.checksums,a.binary))
        result['packaged_member']=binding
        if a.linux_qa:result['qualification']=Q.QA_SCOPE
        reports,selected=partial(a.subset,a.upstream,a.commit,binding,a.run_id,a.attempt,linux_qa=a.linux_qa)
        pairs=link(sites,reports)
        Q.need(len(pairs)==335,'unexpected represented subset size')
        result.update(report(sites,pairs))
        result['bounded_subset']=dict(raw=selected['raw_pass'],qualified=selected['selected_source_semantics_pass'] if a.linux_qa else selected['release_gate_pass'],counts=selected['counts'])
        result['receipt_sha256']={f.name:Q.digest(f) for f in a.subset.glob('*.json')}
        # Fresh subprocess, temporary absent output, and exact already verified
        # member. A prior worktree receipt cannot be used in place of this run.
        stamp=read(a.subset/'candidate-run.json')
        observed=collect_local_shards(a.upstream,a.binary,binding,stamp,sites,pairs,result)
        reference_build=reference_build_input(a.reference_build,a.reference_build_rc,result)
        def archive_checkpoint(rows,bundles):
            result['fresh_runtime_matrix']=bundles
            result.update(report(sites,rows));result['bounded_paired_declarations']=len(rows)
            save_checkpoint(a.out,result)
        archive_checkpoint(observed,{})
        observed,bundles=fresh_runtime_matrix.collect(a.upstream,a.binary,binding,stamp,sites,observed,reference_build,checkpoint=archive_checkpoint)
        result['fresh_runtime_matrix']=bundles
        result.update(report(sites,observed));result['bounded_paired_declarations']=len(observed)
        save_checkpoint(a.out,result)
        def checkpoint(rows,bundles):
            result['fresh_extraction_probe']=bundles
            result.update(report(sites,rows));result['bounded_paired_declarations']=len(rows)
            save_checkpoint(a.out,result)
        try:
            probe,subject=library_probe.bind(a.subset,binding,stamp)
            observed,probe_bundles=fresh_runtime_matrix.collect_probe(a.upstream,probe,subject,stamp,sites,observed,checkpoint=checkpoint)
            result['fresh_extraction_probe']=probe_bundles
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,AssertionError,subprocess.SubprocessError) as error:
            result['fresh_extraction_probe_error']=str(error)
        def route_checkpoint(rows,bundles):
            result['fresh_route_probe']=bundles
            result.update(report(sites,rows));result['bounded_paired_declarations']=len(rows)
            save_checkpoint(a.out,result)
        try:
            probe,subject=route_probe.bind(a.subset,binding,stamp)
            observed,route_bundles=fresh_runtime_matrix.collect_route(a.upstream,probe,subject,stamp,sites,observed,checkpoint=route_checkpoint)
            result['fresh_route_probe']=route_bundles
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,AssertionError,subprocess.SubprocessError) as error:
            result['fresh_route_probe_error']=str(error)
        def utility_checkpoint(rows,bundles):
            result['fresh_source_utility_probe']=bundles
            result.update(report(sites,rows));result['bounded_paired_declarations']=len(rows)
            save_checkpoint(a.out,result)
        try:
            probe,subject=library_probe.bind(a.subset,binding,stamp)
            observed,utility_bundles=fresh_runtime_matrix.collect_utility(a.upstream,probe,subject,stamp,sites,observed,checkpoint=utility_checkpoint)
            result['fresh_source_utility_probe']=utility_bundles
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,AssertionError,subprocess.SubprocessError) as error:
            result['fresh_source_utility_probe_error']=str(error)
        def core_checkpoint(rows,bundles):
            result['fresh_core_query_probe']=bundles
            result.update(report(sites,rows));result['bounded_paired_declarations']=len(rows)
            save_checkpoint(a.out,result)
        try:
            probe,subject=core_query_probe.bind(a.subset,binding,stamp)
            observed,core_bundles=fresh_runtime_matrix.collect_core(a.upstream,probe,subject,stamp,sites,observed,checkpoint=core_checkpoint)
            result['fresh_core_query_probe']=core_bundles
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,AssertionError,subprocess.SubprocessError) as error:
            result['fresh_core_query_probe_error']=str(error)
        def preparse_checkpoint(rows,bundles):
            result['fresh_preparse_utility_probe']=bundles
            result.update(report(sites,rows));result['bounded_paired_declarations']=len(rows)
            save_checkpoint(a.out,result)
        try:
            probe,subject=library_probe.bind(a.subset,binding,stamp)
            observed,preparse_bundles=fresh_runtime_matrix.collect_preparse(a.upstream,probe,subject,stamp,sites,observed,checkpoint=preparse_checkpoint)
            result['fresh_preparse_utility_probe']=preparse_bundles
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,AssertionError,subprocess.SubprocessError) as error:
            result['fresh_preparse_utility_probe_error']=str(error)
        def synthesis_checkpoint(rows,bundles):
            result['fresh_synthesis_archive']=bundles
            result.update(report(sites,rows));result['bounded_paired_declarations']=len(rows)
            save_checkpoint(a.out,result)
        try:
            observed,synthesis_bundles=fresh_runtime_matrix.collect_synthesis(a.upstream,a.binary,binding,stamp,sites,observed,reference_build,checkpoint=synthesis_checkpoint)
            result['fresh_synthesis_archive']=synthesis_bundles
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,AssertionError,subprocess.SubprocessError) as error:
            result['fresh_synthesis_archive_error']=str(error)
        def context_checkpoint(rows,bundles):
            result['fresh_context_archive']=bundles
            result.update(report(sites,rows));result['bounded_paired_declarations']=len(rows)
            save_checkpoint(a.out,result)
        try:
            observed,context_bundles=fresh_runtime_matrix.collect_context(a.upstream,a.binary,binding,stamp,sites,observed,checkpoint=context_checkpoint)
            result['fresh_context_archive']=context_bundles
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,AssertionError,subprocess.SubprocessError) as error:
            result['fresh_context_archive_error']=str(error)
        def mixed_checkpoint(rows,bundles):
            result['fresh_mixed_graph_navigation']=bundles
            result.update(report(sites,rows));result['bounded_paired_declarations']=len(rows)
            save_checkpoint(a.out,result)
        try:
            # The earlier optional role checkpoints survive any mixed producer or consumer refusal.
            graph_exe,receipt=graph_navigation_probe.bind(a.subset,binding,stamp)
            mixed={'member':binding,'graph_probe_receipt':receipt}
            observed,mixed_bundles=fresh_runtime_matrix.collect_mixed(a.upstream,a.binary,mixed,stamp,sites,observed,graph_exe=graph_exe,checkpoint=mixed_checkpoint)
            result['fresh_mixed_graph_navigation']=mixed_bundles
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,AssertionError,subprocess.SubprocessError) as error:
            result['fresh_mixed_graph_navigation_error']=str(error)
        def directory_checkpoint(rows,bundles):
            result['fresh_directory_scope']=bundles
            result.update(report(sites,rows));result['bounded_paired_declarations']=len(rows)
            save_checkpoint(a.out,result)
        try:
            observed,directory_bundles=fresh_runtime_matrix.collect_directory_scope(a.upstream,a.binary,binding,stamp,sites,observed,checkpoint=directory_checkpoint)
            result['fresh_directory_scope']=directory_bundles
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,AssertionError,subprocess.SubprocessError) as error:
            result['fresh_directory_scope_error']=str(error)
        def checkout_sync_checkpoint(rows,bundles):
            result['fresh_checkout_sync']=bundles
            result.update(report(sites,rows));result['bounded_paired_declarations']=len(rows)
            save_checkpoint(a.out,result)
        try:
            observed,sync_bundles=fresh_runtime_matrix.collect_checkout_sync(a.upstream,a.binary,binding,stamp,sites,observed,checkpoint=checkout_sync_checkpoint,reference_build=reference_build)
            result['fresh_checkout_sync']=sync_bundles
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,AssertionError,subprocess.SubprocessError) as error:
            result['fresh_checkout_sync_error']=str(error)
        def worktree_checkpoint(rows,bundles):
            result['fresh_worktree_archive']=bundles
            result.update(report(sites,rows));result['bounded_paired_declarations']=len(rows)
            save_checkpoint(a.out,result)
        try:
            observed,worktree_bundles=fresh_runtime_matrix.collect_worktree(a.upstream,a.binary,binding,stamp,sites,observed,checkpoint=worktree_checkpoint)
            result['fresh_worktree_archive']=worktree_bundles
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,AssertionError,subprocess.SubprocessError) as error:
            result['fresh_worktree_archive_error']=str(error)
        def public_mcp_checkpoint(rows,bundles):
            result['fresh_public_mcp_archive']=bundles
            result.update(report(sites,rows));result['bounded_paired_declarations']=len(rows)
            save_checkpoint(a.out,result)
        try:
            observed,public_mcp_bundles=fresh_runtime_matrix.collect_public_mcp(a.upstream,a.binary,binding,stamp,sites,observed,checkpoint=public_mcp_checkpoint)
            result['fresh_public_mcp_archive']=public_mcp_bundles
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,AssertionError,subprocess.SubprocessError) as error:
            result['fresh_public_mcp_archive_error']=str(error)
        def import_catalog_checkpoint(rows,bundles):
            result['fresh_import_catalog_probe']=bundles
            result.update(report(sites,rows));result['bounded_paired_declarations']=len(rows)
            save_checkpoint(a.out,result)
        try:
            probe,subject=import_catalog_probe.bind(a.subset,binding,stamp)
            observed,import_catalog_bundles=fresh_runtime_matrix.collect_import_catalog(a.upstream,probe,subject,stamp,sites,observed,checkpoint=import_catalog_checkpoint)
            result['fresh_import_catalog_probe']=import_catalog_bundles
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,AssertionError,subprocess.SubprocessError) as error:
            result['fresh_import_catalog_probe_error']=str(error)
        def scip_checkpoint(rows,bundles):
            result['fresh_scip_inspection_probe']=bundles
            result.update(report(sites,rows));result['bounded_paired_declarations']=len(rows)
            save_checkpoint(a.out,result)
        try:
            scip_exe,receipt=scip_inspection_probe.bind(a.subset,binding,stamp)
            scip={'member':binding,'scip_probe_receipt':receipt}
            observed,scip_bundles=fresh_runtime_matrix.collect_scip_inspection(a.upstream,a.binary,scip,stamp,sites,observed,scip_exe=scip_exe,checkpoint=scip_checkpoint)
            result['fresh_scip_inspection_probe']=scip_bundles
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,AssertionError,subprocess.SubprocessError) as error:
            result['fresh_scip_inspection_probe_error']=str(error)
        result.update(report(sites,observed))
        result['bounded_paired_declarations']=len(observed)


    except (ValueError,TypeError,KeyError,OSError,subprocess.SubprocessError) as err:
        result['error']=str(err)
    save_checkpoint(a.out,result)
    print(json.dumps({k:v for k,v in result.items() if k not in ('sites','receipt_sha256','fresh_runtime_matrix','fresh_extraction_probe','fresh_route_probe','fresh_source_utility_probe','fresh_preparse_utility_probe','fresh_core_query_probe','fresh_synthesis_archive','fresh_context_archive','fresh_mixed_graph_navigation','fresh_directory_scope','fresh_checkout_sync','fresh_worktree_archive','fresh_public_mcp_archive','fresh_import_catalog_probe','fresh_scip_inspection_probe','rejected_reference_build')},ensure_ascii=False))
    return 1
if __name__=='__main__':raise SystemExit(main())
