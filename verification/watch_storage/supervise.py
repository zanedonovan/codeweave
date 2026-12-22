"""One child per fixture, bounded lifetime; independently reaps it while Vitest's synchronous calls wait."""
import os, signal, subprocess, sys, time
from pathlib import Path
work=Path(sys.argv[1]); parent=int(sys.argv[2]); started=time.monotonic()
if os.getppid()!=parent:sys.exit(1)
# O_RDWR avoids a blocked FIFO open if Vitest exits before the child starts.
with os.fdopen(os.open(work/"input",os.O_RDWR),"rb") as inp, (work/"output").open("wb") as out, (work/"stderr").open("wb") as err:
    p=subprocess.Popen(sys.argv[3:],stdin=inp,stdout=out,stderr=err)
    try:
        while p.poll() is None:
            if (work/"stop").exists() or os.getppid()!=parent or time.monotonic()-started>60:
                p.send_signal(signal.SIGTERM)
                try:p.wait(timeout=6)
                except subprocess.TimeoutExpired:p.kill()
                break
            time.sleep(.025)
    finally:
        if p.poll() is None:p.kill()
        status=p.wait()
        (work/"exit.new").write_text(str(status))
        (work/"exit.new").rename(work/"exit")
