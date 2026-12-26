"""Release decisions for one pinned inventory of executed upstream bodies; never pool library and CLI coverage."""
import hashlib
import os
import sys
import tempfile
import json
from pathlib import Path
import subprocess
import re,tarfile

from check_reference import PIN

HERE=Path(__file__).resolve().parent
ROOT=HERE.parents[1]
COUNTS={"portable-bodies":14,"extraction-bodies":130,"extended-extract":116,"extended-graph":5,"resolution-bodies":70}
LIB={"extraction-bodies","extended-extract"}
CONTRACT=HERE/"body-gate/inventory.json"
CONTRACT_SHA="a771fbf1c0286ea420a4097dfd5b4e15e1d272140d1fa00fc5c3c4dfbf42d4b2"
RUNNER_FILES=(
    "portable_bodies/adapter.mjs","portable_bodies/run.py",
    "extraction_bodies/adapter.mjs","extraction_bodies/run_extraction.py","extraction_bodies/sites.cjs",
    "extended_bodies/extract-adapter.mjs","extended_bodies/graph-adapter.mjs","extended_bodies/select.cjs","extended_bodies/run_phase8.py",
    "resolution_bodies/adapter.mjs","resolution_bodies/run.py","resolution_bodies/body_manifest.json","resolution_bodies/sites.cjs")

def need(ok,msg):
    if not ok:raise ValueError(msg)
def read(p):return json.loads(Path(p).read_bytes())
def sha(b):return hashlib.sha256(b).hexdigest()
def digest(p):
    with Path(p).open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
def canonical(v):return json.dumps(v,ensure_ascii=False,sort_keys=True,separators=(",",":")).encode()
def inventory():
    need(digest(CONTRACT)==CONTRACT_SHA,"unreviewed body declaration scope")
    return read(CONTRACT)
def signature(c):
    return {k:v for k,v in c.items() if k not in ("reference","rust")}
def scope_digest(rows):
    return sha(canonical(sorted([signature(c) for c in rows],key=canonical)))
def git(root,*args):
    return subprocess.check_output(["git","-C",root,*args]).strip()
def runner_hashes():return {f:digest(HERE.parent/f) for f in RUNNER_FILES}
def clean_revision(root,expected):
    need(git(root,"rev-parse","HEAD").decode()==expected,"checkout not at required revision")
    subprocess.run(["git","-C",root,"diff","--quiet","HEAD","--"],check=True)
def source_hashes(up):
    names=inventory()["sources"]
    hashes={n:sha(subprocess.check_output(["git","-C",up,"cat-file","blob",PIN+":__tests__/"+n+".test.ts"])) for n in names}
    need(hashes==names,"bytes of original body files differ")
    return hashes

def bind_archive(archive,manifest,cli):
    rows=manifest.read_text().splitlines();digest_archive=digest(archive)
    m=re.fullmatch(r"(codeweave-v[0-9]+\.[0-9]+\.[0-9]+)-x86_64-unknown-linux-gnu\.tar\.gz",archive.name)
    need(m,"unexpected candidate archive name")
    targets=("aarch64-apple-darwin","x86_64-apple-darwin","aarch64-unknown-linux-gnu","x86_64-unknown-linux-gnu")
    expected={f"{m[1]}-{t}.tar.gz" for t in targets}
    entries=[re.fullmatch(r"([a-f0-9]{64})  ([A-Za-z0-9._-]+)",line) for line in rows]
    need(len(entries)==4 and all(entries) and {e[2] for e in entries}==expected and
         rows.count(digest_archive+"  "+archive.name)==1,"candidate archive not in verified four-host checksum list")
    with tarfile.open(archive,"r:gz") as tg:
        members=[m for m in tg if m.name=="codeweave"];need(len(members)==1 and members[0].isreg(),"no unique archived executable")
        with tg.extractfile(members[0]) as stream:inner=hashlib.file_digest(stream,"sha256").hexdigest()
    need(inner==digest(cli),"CLI is not the actual verified archive member")
    return {"archive":archive.name,"archive_sha256":digest_archive,"checksum_manifest_sha256":digest(manifest),"member_sha256":inner}
QA_SCOPE = "linux-reference-qa-only"


def bind_linux_qa_archive(archive, manifest, cli, commit, run, attempt):
    """Independently verify one QA archive, never a four-host release set."""
    need(os.environ.get("GITHUB_EVENT_NAME") == "push" and
         re.fullmatch(r"refs/heads/qa/reference-linux-[A-Za-z0-9._-]+", os.environ.get("GITHUB_REF", "")) and
         os.environ.get("GITHUB_REPOSITORY") == "zanedonovan/codeweave" and
         [os.environ.get(k) for k in ("GITHUB_SHA","GITHUB_RUN_ID","GITHUB_RUN_ATTEMPT")] == [commit,run,attempt],
         "Linux QA binding requires matching explicit workflow attempt")
    need(re.fullmatch(r"[0-9a-f]{40}",commit) and all(re.fullmatch(r"[1-9][0-9]*",s) for s in (run,attempt)), "invalid candidate identity")
    clean_revision(ROOT,commit)
    archive,manifest,cli=map(Path,(archive,manifest,cli))
    m=re.fullmatch(r"(codeweave-(v[0-9]+\.[0-9]+\.[0-9]+))-x86_64-unknown-linux-gnu\.tar\.gz",archive.name)
    need(m and manifest.parent==archive.parent and manifest.name=="linux-qa.SHA256SUMS", "wrong Linux QA archive/manifest name")
    # Use the same strict single-target custody code as the producer/collector.
    # This imports only the current candidate's tracked packaging module.
    packaging_path=str(ROOT/"packaging")
    sys.path.insert(0,packaging_path)
    try:
        import linux_qa_attempt as qa
    finally:
        sys.path.remove(packaging_path)
    need(Path(qa.__file__).resolve()==ROOT/"packaging/linux_qa_attempt.py", "wrong QA custody module")
    expected=qa.identity(commit,git(ROOT,"rev-parse","HEAD^{tree}").decode(),run,attempt)
    stamp_path=archive.with_name(qa.STAMP)
    first=(qa.digest(archive),qa.digest(manifest),qa.digest(stamp_path),qa.digest(cli))
    with tempfile.TemporaryDirectory() as work:
        extracted=Path(work).resolve()/"candidate"
        qa.prepare(m[2],archive.parent,extracted,expected,ROOT)
        need(qa.digest(extracted/"codeweave")==first[3], "CLI is not the verified Linux QA archive member")
    need(first==(qa.digest(archive),qa.digest(manifest),qa.digest(stamp_path),qa.digest(cli)), "Linux QA member or metadata changed")
    return dict(scope=QA_SCOPE,archive=archive.name,archive_sha256=first[0],checksum_manifest_sha256=first[1],
                member_sha256=first[3],producer_stamp_sha256=first[2])


def candidate_provenance(root,revision,cli,probe,log):
    """Observe the actual probe output of cargo on this candidate; unlike CLI it isn't a distributed executable."""
    clean_revision(root,revision)
    paths=["crates/extract","crates/kernel","crates/core","Cargo.toml","Cargo.lock"]
    need(not git(root,"ls-files","--others","--exclude-standard","--",*paths),"untracked production/build files")
    tree={p:git(root,"rev-parse",revision+":"+p).decode() for p in paths}
    rows=[json.loads(line) for line in log.read_text().splitlines() if line.strip()]
    matching=[r for r in rows if r.get("reason")=="compiler-artifact" and r["target"]["name"]=="portable_body_probe"
              and r["target"]["kind"]==["example"] and Path(r["target"]["src_path"]).resolve()==root/"crates/extract/examples/portable_body_probe.rs"
              and str(r["profile"]["opt_level"])=="3" and Path(r["executable"]).resolve()==probe]
    need(len(matching)==1 and rows[-1]=={"reason":"build-finished","success":True},"missing exact successful release-profile Cargo example build")
    cli_hash,probe_hash=digest(cli),digest(probe)
    need(cli_hash!=probe_hash,"CLI and extraction example cannot be the same executable")
    r=matching[0]
    return {"candidate_commit":revision,"candidate_source_objects":tree,"cli_sha256":cli_hash,"probe_sha256":probe_hash,
            "probe_source_sha256":digest(root/"crates/extract/examples/portable_body_probe.rs"),"cargo_lock_sha256":digest(root/"Cargo.lock"),
            "subject":"CLI is the already verified linux-x86_64 archive member. Extraction is a separately built release-profile library example, not that product executable.",
            "probe_package_id":r["package_id"],"probe_features":r["features"],"cargo_artifacts_sha256":digest(log),
            "rustc":subprocess.check_output(["rustc","-vV"],text=True).strip(),"runners_sha256":runner_hashes()}

def headers(profile,r,prov,contract):
    need(r["upstream"]==PIN,"unbound upstream")
    sub="probe_sha256" if profile in LIB else "cli_sha256"
    k="probe_sha256" if profile=="extraction-bodies" else "binary_sha256"
    need(r[k]==prov[sub],"subject digest mismatch: "+profile)
    hs=prov["runners_sha256"]
    files=contract["profiles"][profile]["source_files"]
    original={f:contract["sources"][f] for f in files}
    if profile=="portable-bodies":
        need(r["original_test_sha256"]==original and r["port_adapter_sha256"]==hs["portable_bodies/adapter.mjs"],"portable source/adapter mismatch")
    elif profile=="extraction-bodies":
        need(r["test_sha256"]==original and r["probe_source_sha256"]==prov["probe_source_sha256"] and r["adapter_sha256"]==hs["extraction_bodies/adapter.mjs"],"extraction source/adapter mismatch")
    elif profile in ("extended-extract","extended-graph"):
        mode=profile.split("-")[1];support=("portable_bodies/adapter.mjs" if mode=="graph" else "extraction_bodies/adapter.mjs")
        adapters={mode+"-adapter.mjs":hs["extended_bodies/"+mode+"-adapter.mjs"],"adapter.mjs":hs[support]}
        need(r["profile"]==mode and r["inputs_sha256"]==original and r["adapters_sha256"]==adapters,"extended scope/source/adapter mismatch")
    else:
        bindings={"adapter_sha256":"resolution_bodies/adapter.mjs","runner_sha256":"resolution_bodies/run.py","lane_sha256":"portable_bodies/run.py",
                  "manifest_sha256":"resolution_bodies/body_manifest.json","selection_sha256":"resolution_bodies/sites.cjs"}
        need(r["source_sha256"]==original["resolution"] and all(r[k]==hs[f] for k,f in bindings.items()),"resolution source/adapter mismatch")

def decide(reports,exits,prov):
    contract=inventory();need(set(reports)==set(exits)==set(COUNTS),"required suite missing")
    need(prov["cli_sha256"]!=prov["probe_sha256"] and set(prov["runners_sha256"])==set(RUNNER_FILES),"unbound binaries/adapters")
    totals={};witnesses=[];distinct=set()
    for profile,total in COUNTS.items():
        r=reports[profile];headers(profile,r,prov,contract)
        need(scope_digest(r["cases"])==contract["profiles"][profile]["case_inventory_sha256"] and len(r["cases"])==total,"incomplete or substituted original body identity: "+profile)
        good=0
        for c in r["cases"]:
            ident=(c["file"].removeprefix("__tests__/"),c.get("title",c.get("test")))
            need(ident not in distinct,"same original body credited twice");distinct.add(ident)
            ref,port=c["reference"],c["rust"];status=port["status"]
            need(ref["status"]=="passed" and status in ("passed","failed"),"invalid or missing actual reference/candidate outcome")
            if profile=="resolution-bodies":
                need(ref["phase"]=="body_asserted" and (status=="passed" and port["phase"]=="body_asserted" or status=="failed" and port["phase"] in ("body_assertion_failed","native_index_refused_before_assertions")),"invalid resolution execution phase")
            if status=="passed": good+=1
            else:
                need(isinstance(port.get("failure"),str) and port["failure"],"missing concrete Vitest failure")
                witnesses.append({"profile":profile,**signature(c),"outcome":port})
        if profile!="portable-bodies":
            need((r["total"],r["reference_passed"],r["native_passed"])==(total,total,good),"falsified suite counters")
        need(type(exits[profile]) is int and exits[profile]==int(total!=good),"strict runner exit disagrees with observed bodies")
        totals[profile]={"attempted":total,"upstream_passed":total,"native_passed":good,"subject":"library" if profile in LIB else ("packaged-linux-qa-cli" if prov.get("qualification")==QA_SCOPE else "local-cli" if "qualification" in prov else "packaged-cli")}
    need(len(distinct)==335,"unexpected total upstream body inventory")
    return {"upstream":PIN,"provenance":prov,"raw_pass":not witnesses,"counts":totals,"strict_runner_exit":exits,
            "raw_failures":witnesses,"release_gate_pass":not witnesses and prov.get("qualification")!=QA_SCOPE,"semantic_qualifications":[],"remaining":list(witnesses)}
