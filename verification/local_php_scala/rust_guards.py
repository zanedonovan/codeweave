"""Warm SQLite and fresh-graph controls paired with real offline Cargo/rustc; runs no fixture."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def digest(path):
    return hashlib.file_digest(path.open("rb"), "sha256").hexdigest()


def write(root, rel, source):
    dest = root / rel
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_text(source)
    return dest


def graph(cli, db, root, checks):
    def cmd(*args):
        return json.loads(subprocess.check_output(
            [cli, "--db", db, "--repo", "r", "--json", *args], text=True, timeout=60))
    rev = cmd("sync" if db.exists() else "index", root)["revision"]
    out = []
    for path, caller, expected_path, name in checks:
        g = cmd("callees", caller, "--file", path)
        assert not g["truncated"] and g["revision"] == rev
        nodes = {n["id"]: n for n in g["nodes"]}
        out.append(any(e["kind"] == "calls" and nodes[e["to"]["id"]]["filePath"] == expected_path
                       and nodes[e["to"]["id"]]["name"] == name for e in g["edges"]))
    return rev, out


def compiler(command, env, error):
    p = subprocess.run(command, env=env, text=True, capture_output=True, timeout=60)
    if error is None:
        assert p.returncode == 0, (command, p.stderr)
    else:
        assert p.returncode != 0 and error in p.stderr, (command, error, p.stderr)
    return "accepted" if error is None else error


def measure(cli):
    rows = []
    with tempfile.TemporaryDirectory() as td:
        w = Path(td)
        env = dict(os.environ, CARGO_NET_OFFLINE="true", CARGO_TARGET_DIR=str(w/"target"),
                   CARGO_INCREMENTAL="0", CARGO_PROFILE_DEV_DEBUG="0", LC_ALL="C")
        env.setdefault("LLVM_PROFILE_FILE", str(w/"%p.profraw"))
        root = w/"module"
        write(root, "tool/Cargo.toml", "[package]\nname='local-tool'\nversion='1.0.0'\nedition='2021'\n")
        write(root, "tool/src/lib.rs", "pub fn check() {}\n")
        specs = [("app/checks/smoke.rs", "--test", "smoke"), ("app/src/main.rs", "--bin", "app"),
                 ("app/src/bin/second/main.rs", "--bin", "second")]
        for path, _, _ in specs:
            write(root,path,"use helper::check;\npub fn observed(){check();}\nfn main(){observed();}\n")
        for i,(label,dep,pkg,gate,expect) in enumerate([
            ("normal","dependencies","local-tool","",[None,None,None]),
            ("dev","dev-dependencies","local-tool","",[None,"E0432","E0432"]),
            ("gated","dependencies","local-tool","[[bin]]\nname='app'\nrequired-features=['manual']\n",
             [None,"requires the features",None]),
            ("wrong-package","dependencies","wrong-package-name","",["no matching package named"]*3),
            ("restore","dependencies","local-tool","",[None,None,None])]):
            manifest=write(root,"app/Cargo.toml","[package]\nname='app'\nversion='1.0.0'\nedition='2021'\nautotests=false\n"
                           f"[features]\nmanual=[]\n[{dep}]\nhelper={{path='../tool',package='{pkg}'}}\n"
                           "[[test]]\nname='smoke'\npath='checks/smoke.rs'\n"+gate)
            observed=[compiler(["cargo","check","--offline","--quiet","--manifest-path",manifest,flag,target],
                               env,err) for (_,flag,target),err in zip(specs,expect)]
            checks=[(p,"observed","tool/src/lib.rs","check") for p,_,_ in specs]
            warm=graph(cli,w/"targets.db",root,checks)
            assert warm==graph(cli,w/f"c-{i}.db",root,checks) and warm[1]==[e is None for e in expect],(label,warm)
            rows.append(dict(case=label,manifest_sha256=digest(manifest),compiler=observed,edges=warm[1]))
        factory=w/"factory"
        base="struct Item{v:i32}\nimpl Item { fn make()->Self{Item{v:1}} fn get(&self)->i32{self.v} }\nfn read()->i32{Item::make().get()}\n"
        for i,(label,source,err) in enumerate([
                ("ordinary",base,None),("unbound-generic",base.replace("fn make()","fn make<T>()"),"E0282"),
                ("option",base.replace("->Self{Item{v:1}}","->Option<Self>{Some(Item{v:1})}"),"E0599"),
                ("lexical-shadow",base.replace("read()->i32{","read()->i32{struct Item{};"),"E0599"),
                ("ordinary-restored",base,None)]):
            path=write(factory,"factory.rs",source)
            mir=w/"factory.mir"
            result=compiler(["rustc","--edition=2021","--crate-type=lib","--emit=mir","-o",mir,path],env,err)
            if err is None:
                assert "Item::get(" in mir.read_text() or "get(move" in mir.read_text(),mir.read_text()
            checks=[("factory.rs","read","factory.rs","get")]
            warm=graph(cli,w/"factory.db",factory,checks)
            assert warm==graph(cli,w/f"f-{i}.db",factory,checks) and warm[1]==[err is None]
            rows.append(dict(case=label,source_sha256=digest(path),compiler=result,edges=warm[1]))
    return dict(driver_sha256=digest(Path(__file__)),cli_sha256=digest(cli),rustc=subprocess.check_output(
        ["rustc","--version"],text=True).strip(),cargo=subprocess.check_output(["cargo","--version"],text=True).strip(),
        new_upstream_sites=0,cases=rows)


if __name__=="__main__":
    cli,dest=map(lambda s:Path(s).resolve(),sys.argv[1:])
    report=measure(cli)
    dest.write_text(json.dumps(report,indent=2)+"\n")
    print(len(report["cases"]), "factory and manifest variants")
