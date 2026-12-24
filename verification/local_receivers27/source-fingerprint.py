import hashlib,subprocess
from pathlib import Path
paths=sorted(set(subprocess.check_output(['git','ls-files','-co','--exclude-standard','-z','--','crates','Cargo.toml','Cargo.lock']).split(b'\0'))-{b''})
h=hashlib.sha256()
for path in paths:
 p=Path(path.decode());h.update(path+b'\0')
 with p.open('rb') as f:h.update(hashlib.file_digest(f,'sha256').digest())
print(h.hexdigest(),len(paths))
