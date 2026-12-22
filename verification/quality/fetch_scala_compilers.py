"""Populate a new job-local directory from the fixed Maven Central manifest. Never install a compiler on PATH."""
import argparse,hashlib,json,re,subprocess
from pathlib import Path
from body_dialect import TOOL,JARS
from whole_body import digest,need

def fetch(out):
    manifest=TOOL/"compiler-jars.json";need(digest(manifest)==JARS,"unexpected Scala jar manifest")
    out.mkdir(parents=True,exist_ok=False)
    for x in json.loads(manifest.read_bytes()):
        name=x["file"];url=x["url"]
        need(re.fullmatch(r"[a-z0-9._-]+\.jar",name) and url.startswith("https://repo.maven.apache.org/maven2/org/") and url.endswith("/"+name),"unexpected compiler artifact")
        dest=out/name
        # No redirects or code execution; check every jar before it is put on the compiler classpath.
        subprocess.run(["curl","--disable","--silent","--show-error","--fail","--proto","=https","--max-time","120","--retry","2","--max-filesize","33554432","--output",dest,url],check=True)
        need(digest(dest)==x["sha256"],"unexpected downloaded compiler "+name)
if __name__=="__main__":
    q=argparse.ArgumentParser(description=__doc__);q.add_argument("output",type=Path);fetch(q.parse_args().output)
