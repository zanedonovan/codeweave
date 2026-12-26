#!/usr/bin/env python3
"""Replay every predeclared body; on a failed suite preserve its full raw output rather than stopping the remaining profiles."""
import argparse,json,os,subprocess,sys
from pathlib import Path
import whole_body as Q
import library_probe
import route_probe
import core_query_probe
import body_controls,run_body_controls,body_dialect,run_body_dialect

def commands(up,cli,probe,out):
    base=Q.HERE.parent
    return {
        "portable-bodies":[base/"portable_bodies/run.py","--upstream",up,"--binary",cli,"--out",out/"portable-bodies.json","--strict"],
        "extraction-bodies":[base/"extraction_bodies/run_extraction.py","--upstream",up,"--probe",probe,"--out",out/"extraction-bodies.json","--strict"],
        **{"extended-"+p:[base/"extended_bodies/run_phase8.py","--upstream",up,"--binary",subject,"--profile",p,"--out",out/("extended-"+p+".json"),"--strict"] for p,subject in (("extract",probe),("graph",cli))},
        "resolution-bodies":[base/"resolution_bodies/run.py",up,cli,out/"resolution-bodies.json","--strict"],
    }

def record_route_error(out,error):
    # Optional failure cannot discard the already qualified mandatory report.
    # A partial receipt is not a valid route subject, even if the sidecar fails.
    try:(out/route_probe.RECEIPT).unlink(missing_ok=True)
    except OSError:pass
    try:(out/route_probe.ERROR).write_text(json.dumps({'error':str(error)})+'\n')
    except OSError as write_error:print(f'Optional route receipt unavailable: {write_error}',file=sys.stderr)

def record_core_error(out,error):
    # Optional failure cannot discard the already qualified mandatory report.
    # A partial receipt is not a valid core subject, even if the sidecar fails.
    try:(out/core_query_probe.RECEIPT).unlink(missing_ok=True)
    except OSError:pass
    try:(out/core_query_probe.ERROR).write_text(json.dumps({'error':str(error)})+'\n')
    except OSError as write_error:print(f'Optional core receipt unavailable: {write_error}',file=sys.stderr)

def main():
    p=argparse.ArgumentParser(description=__doc__)
    for k in ("upstream","candidate","binary","probe","out"):p.add_argument("--"+k,type=Path,required=True)
    p.add_argument("--scala-jars",type=Path,required=True,help="Directory containing both exact hash-pinned compilers")
    p.add_argument("--commit",required=True)
    for k in ("cargo-log","archive","checksums","route-probe","route-cargo-log","route-build-rc","core-probe","core-cargo-log","core-build-rc"):p.add_argument("--"+k,type=Path)
    mode=p.add_mutually_exclusive_group()
    mode.add_argument("--diagnostic",action="store_true",help="Local artifacts only; never qualifies an uploaded candidate")
    mode.add_argument("--linux-qa",action="store_true",help="Explicit current single-target Linux QA archive; never qualifies release")
    a=p.parse_args()
    up,root,cli,probe,out=(x.resolve() for x in (a.upstream,a.candidate,a.binary,a.probe,a.out))
    out.mkdir(parents=True,exist_ok=False)
    Q.clean_revision(up,Q.PIN);Q.source_hashes(up)
    def provenance():
        if a.diagnostic:
            return {"qualification":"local diagnostic only; no authenticated relation to a release archive or matching probe build",
                    "diagnostic_source_reference_not_binary_attestation":Q.git(root,"rev-parse","--verify",a.commit+"^{commit}").decode(),"cli_sha256":Q.digest(cli),"probe_sha256":Q.digest(probe),
                    "probe_source_sha256":Q.digest(root/"crates/extract/examples/portable_body_probe.rs"),"runners_sha256":Q.runner_hashes()}
        Q.need(root==Q.ROOT and a.cargo_log and a.archive and a.checksums,"verified release inputs required")
        p=Q.candidate_provenance(root,a.commit,cli,probe,a.cargo_log.resolve())
        if a.linux_qa:
            p["qualification"]=Q.QA_SCOPE
            p["release_member"]=Q.bind_linux_qa_archive(a.archive.resolve(),a.checksums.resolve(),cli,a.commit,os.environ.get("GITHUB_RUN_ID",""),os.environ.get("GITHUB_RUN_ATTEMPT",""))
        else:p["release_member"]=Q.bind_archive(a.archive.resolve(),a.checksums.resolve(),cli)
        return p
    pre=provenance()
    (out/"provenance.json").write_text(json.dumps(pre,indent=2)+"\n")
    optional_route=None
    if not a.diagnostic:
        try:
            Q.need(a.route_probe and a.route_cargo_log and a.route_build_rc,'route example build inputs unavailable')
            marker=Path(os.environ['RUNNER_TEMP']).resolve(strict=True)/'route-build-rc'
            Q.need(a.route_build_rc==marker,'wrong route build marker path')
            rc=library_probe.read_bytes(marker,128)
            Q.need(rc==b'0\n','route example build did not complete successfully')
            optional_route=route_probe.capture(a.route_probe,a.route_cargo_log,pre)
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,subprocess.SubprocessError) as error:
            record_route_error(out,error)
    optional_core=None
    if not a.diagnostic:
        try:
            Q.need(a.core_probe and a.core_cargo_log and a.core_build_rc,'core example build inputs unavailable')
            marker=Path(os.environ['RUNNER_TEMP']).resolve(strict=True)/'core-build-rc'
            Q.need(a.core_build_rc==marker,'wrong core build marker path')
            rc=library_probe.read_bytes(marker,128)
            Q.need(rc==b'0\n','core example build did not complete successfully')
            optional_core=core_query_probe.capture(a.core_probe,a.core_cargo_log,pre)
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,subprocess.SubprocessError) as error:
            record_core_error(out,error)
    reports={};exits={};failures=[]
    for name,args in commands(up,cli,probe,out).items():
        with (out/(name+".log")).open("w") as stream:
            try:ret=subprocess.run([sys.executable,"-B",*args],stdout=stream,stderr=subprocess.STDOUT,timeout=600)
            except subprocess.TimeoutExpired:failures.append(name+": timed out");continue
        exits[name]=ret.returncode
        file=out/(name+".json")
        if ret.returncode not in (0,1) or not file.is_file():failures.append(name+": no complete reporter outcome");continue
        reports[name]=Q.read(file)
    (out/"runner-exits.json").write_text(json.dumps(exits,indent=2)+"\n")
    Q.need(not failures,"; ".join(failures))
    result=Q.decide(reports,exits,pre)
    # First retain an unaltered raw decision, irrespective of optional language proof.
    (out/"raw.json").write_text(json.dumps(result,indent=2)+"\n")
    for profile,v in result["counts"].items():
        print(f"{profile}: reference {v['upstream_passed']}/{v['attempted']}, {v['subject']} {v['native_passed']}/{v['attempted']}",flush=True)
    controls=run_body_controls.replay(up,cli)
    (out/"compiler-public-controls.json").write_text(json.dumps(controls,indent=2)+"\n")
    result=body_controls.apply(result,controls)
    dialect=run_body_dialect.replay(up,cli,a.scala_jars.resolve())
    (out/"scala-dialect-controls.json").write_text(json.dumps(dialect,indent=2)+"\n")
    result=body_dialect.apply(result,dialect)
    result["selected_source_semantics_pass"]=result["release_gate_pass"]
    if a.diagnostic or a.linux_qa:result["release_gate_pass"]=False
    Q.need(provenance()==pre,"candidate artifacts or source changed while measuring")
    Q.clean_revision(up,Q.PIN);Q.source_hashes(up)
    (out/"decision.json").write_text(json.dumps(result,indent=2)+"\n")
    if not a.diagnostic:
        try:library_probe.stage(out,pre,probe,a.cargo_log.resolve())
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,subprocess.SubprocessError) as error:
            (out/"library-probe-error.json").write_text(json.dumps({"error":str(error)})+"\n")
    if optional_route is not None:
        try:route_probe.stage(out,pre,a.route_probe,a.route_cargo_log,optional_route)
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,subprocess.SubprocessError) as error:
            record_route_error(out,error)
    if optional_core is not None:
        try:core_query_probe.stage(out,pre,a.core_probe,a.core_cargo_log,optional_core)
        except (ValueError,TypeError,KeyError,OSError,RuntimeError,subprocess.SubprocessError) as error:
            record_core_error(out,error)
    print(f"Raw all-335 pass={result['raw_pass']}; individually confirmed={len(result['semantic_qualifications'])}; remaining actual body failures={len(result['remaining'])}; release gate={result['release_gate_pass']}")
    return int(not result["selected_source_semantics_pass"]) if a.linux_qa else int(not result["release_gate_pass"])
if __name__=="__main__": raise SystemExit(main())
