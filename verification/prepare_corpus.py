#!/usr/bin/env python3
"""Recreate the same inert, MIT-licensed comparison workload from a pinned Git checkout."""
import argparse,hashlib,json,subprocess
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__);p.add_argument("upstream",type=Path);p.add_argument("dest",type=Path);p.add_argument("--manifest",type=Path);a=p.parse_args()
pin="0be8aa41994daa80a3f2262bed4c6ff12dc4494b"
def git(*args):return subprocess.check_output(["git","-C",str(a.upstream),*args])
if git("rev-parse","HEAD").decode().strip()!=pin:p.error("incorrect upstream revision")
a.dest.mkdir(exist_ok=False,parents=True)
files=git("ls-tree","-r","--name-only",pin,"--","__tests__/fixtures/kernel-parity","src/search/identifier-segments.ts","src/search/query-parser.ts","src/search/query-utils.ts","src/types.ts").decode().splitlines()
for name in files:
    f=a.dest/(name.removeprefix("__tests__/fixtures/"));f.parent.mkdir(parents=True,exist_ok=True);f.write_bytes(git("show",f"{pin}:{name}"))
for name,data in {
"workflow/billing.py":"def normalize_amount(cents):\n    return round(cents)\n\ndef settle_invoice(cents):\n    return normalize_amount(cents)\n",
"workflow/checkout.py":"from .billing import settle_invoice\n\ndef checkout(cents):\n    return settle_invoice(cents)\n\ndef quote(cents):\n    # settle_invoice(cents) is only a comment.\n    return 'settle_invoice(cents)'\n",
"workflow/test_checkout.py":"from .checkout import checkout\n\ndef test_invoice():\n    assert checkout(12) == 12\n",
"workflow/.gitignore":"ignored.py\n",
"workflow/ignored.py":"def ignored_invoice_marker():\n    return 17\n",
"other/isolated.py":"def duplicate_name():\n    return 0\n",
"other/shadow.py":"def duplicate_name():\n    return 1\n",
"other/caller.py":"def missing_binding():\n    return duplicate_name()\n",
}.items():
    f=a.dest/name;f.parent.mkdir(parents=True,exist_ok=True);f.write_text(data,encoding="utf-8")
hashes={str(f.relative_to(a.dest)):hashlib.sha256(f.read_bytes()).hexdigest() for f in sorted(a.dest.rglob("*")) if f.is_file()}
if a.manifest:a.manifest.write_text(json.dumps({"upstream":pin,"files":hashes},indent=2,sort_keys=True)+"\n")
print(f"{len(hashes)} fixture sources/config files prepared (none executed).")
