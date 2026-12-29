"""Replay on pinned built upstream and baseline/candidate CLIs; no project code is run.
Usage: python replay.py UPSTREAM_CHECKOUT OLD_CODEWEAVE NEW_CODEWEAVE
"""
import hashlib
import json
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile

up, old, new = map(lambda arg: str(Path(arg).resolve()), sys.argv[1:])
pin = "0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
if subprocess.check_output(["git", "-C", up, "rev-parse", "HEAD"], text=True).strip() != pin:
    raise ValueError(f"expected original at {pin}")
source_test = "__tests__/extraction.test.ts"
subprocess.run(["git", "-C", up, "diff", "--quiet", pin, "--", source_test, "src"], check=True)
test_sha = hashlib.sha256((Path(up)/source_test).read_bytes()).hexdigest()
legacy = "from django.conf.urls import include, url\n"
modern = "from django.urls import include, re_path\n"
route = "urlpatterns = [url(r'^app/', include('app.urls'))]\n"
# Exact extraction.test.ts L5935 fixture, then source-only stress controls.
base = {"requirements.txt": "django==4.0\n", "app/__init__.py": "",
        "app/views.py": "def home(request):\n    return None\n",
        "app/urls.py": "from django.conf.urls import url\nfrom . import views\nurlpatterns = [url(r'^$', views.home)]\n"}
cases = {
    # original, before, after: the root is listed as a local dependent of app/urls.py.
    "upstream_5935": (legacy + route, (1, 0, 1)),
    "legacy_3_2_marker": (legacy + route, (1, 0, 1)),
    "modern": (modern + route.replace("[url(", "[re_path("), (1, 1, 1)),
    "mixed_legacy_factory": ("from django.conf.urls import url\nfrom django.urls import include\n" + route, (1, 0, 0)),
    "mixed_modern_factory": ("from django.urls import re_path\nfrom django.conf.urls import include\n" + route.replace("[url(", "[re_path("), (1, 0, 0)),
    "missing_include_import": ("from django.conf.urls import url\n" + route, (1, 0, 0)),
    "foreign_include": ("from django.conf.urls import url\nfrom fake import include\n" + route, (1, 0, 0)),
    "shadowed_include": (legacy + "def include(x): return x\n" + route, (1, 0, 0)),
    "shadowed_factory": (legacy + "def url(*args): return args\n" + route, (1, 0, 0)),
    "bare_include": (legacy + "urlpatterns=[include('app.urls')]\n", (0, 0, 0)),
    "missing_target": (legacy + route.replace("'app.urls'", "'gone.urls'"), (0, 0, 0)),
}
js = """
const [up,root]=process.argv.slice(1);
const {CodeGraph}=require(up+'/dist/index.js'), g=require(up+'/dist/extraction/grammars.js');
(async()=>{await g.initGrammars();await g.loadGrammarsForLanguages(['python']);
const cg=CodeGraph.initSync(root);try{await cg.indexAll();cg.resolveReferences();
const file=(await cg.getNodesByKind('file')).find(n=>n.filePath==='app/urls.py');
const impact=[...(await cg.getImpactRadius(file.id,2)).nodes.values()].some(n=>n.filePath==='urls.py');
console.log(JSON.stringify([await cg.getFileDependents('app/urls.py'),impact]))}finally{cg.destroy()}})()
.catch(e=>{console.error(e);process.exitCode=1});
"""

def native(binary, db, *args):
    return json.loads(subprocess.check_output([binary, "--db", str(db), "--repo", "r", "--json", *args]))

def deps(binary, db):
    return native(binary, db, "node", "--file", "app/urls.py", "--symbols-only")["localDependentFiles"]

def impacted(binary, db):
    view = native(binary, db, "impact", "file:app/urls.py", "-f", "app/urls.py", "-d", "2")
    return any(n["filePath"] == "urls.py" for n in view["nodes"])

def snapshot(db):
    with sqlite3.connect(db) as cx:
        # Ignore local integer row IDs and publication timestamps; compare file payloads,
        # exact node data, stored edges and unresolved occurrences of these graph views.
        tables = {"file": "path, language, data", "node": "id, path, data", "edge": "*", "ref": "*"}
        return {t: sorted(cx.execute(f"SELECT {cols} FROM {t}").fetchall()) for t, cols in tables.items()}

result = {"upstream": pin, "upstreamTestFileSha256": test_sha,
          "baselineBinarySha256": hashlib.file_digest(open(old, "rb"), "sha256").hexdigest(),
          "candidateBinarySha256": hashlib.file_digest(open(new, "rb"), "sha256").hexdigest(), "cases": {}}
with tempfile.TemporaryDirectory() as work:
    for label, (source, expected) in cases.items():
        d = Path(work)/label
        paths = {**base, "urls.py": source}
        if label != "upstream_5935":
            paths["requirements.txt"] = "django==3.2\n"
        if label == "upstream_5935":
            result["originalFixtureSha256"] = hashlib.sha256(
                json.dumps(paths, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
        for root in [d/"up", d/"rust"]:
            for name, body in paths.items():
                dest = root/name
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_text(body)
        original, original_impact = json.loads(subprocess.check_output(["node", "-e", js, up, str(d/"up")]))
        db, fresh = d/"upgrade.sqlite", d/"fresh.sqlite"
        old_report = native(old, db, "index", d/"rust")
        before, before_impact = deps(old, db), impacted(old, db)
        change = native(new, db, "index", d/"rust")
        after, after_impact = deps(new, db), impacted(new, db)
        cold = native(new, fresh, "index", d/"rust")
        noop = native(new, db, "index", d/"rust")
        assert change["published"] and change["revision"] != old_report["revision"]
        assert cold["revision"] == change["revision"] and snapshot(db) == snapshot(fresh)
        assert not noop["published"] and noop["revision"] == change["revision"]
        observations = [original, before, after]
        assert observations == [["urls.py"] if y else [] for y in expected], (label, observations)
        impact = [original_impact, before_impact, after_impact]
        assert impact == list(map(bool, expected)), (label, impact)
        result["cases"][label] = {"dependents": observations, "incomingDepth2RootUrlconf": impact}
result["oldArchiveRepublishedFreshEquivalentThenNoop"] = len(cases)
print(json.dumps(result, indent=2))
