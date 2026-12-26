"""Exec one exact child with a bounded regular stdin file and output-file limit."""
import os
from pathlib import Path
import resource
import stat
import sys

MAX_FILE=512*1024*1024
MAX_INPUT=2*1024*1024

def main():
    if len(sys.argv)<5 or sys.argv[3]!='--':
        raise ValueError('invalid bounded command')
    limit=int(sys.argv[1])
    if not 0<limit<=MAX_FILE:raise ValueError('invalid file bound')
    argument=sys.argv[2];argv=sys.argv[4:];exe=Path(argv[0])
    if not exe.is_absolute() or exe.resolve(strict=True)!=exe or not exe.is_file():
        raise ValueError('noncanonical executable')
    resource.setrlimit(resource.RLIMIT_FSIZE,(limit,limit))
    if argument=='-':fd=os.open('/dev/null',os.O_RDONLY)
    else:
        p=Path(argument)
        if not p.is_absolute() or p.resolve(strict=True)!=p:raise ValueError('noncanonical stdin')
        before=p.lstat()
        fd=os.open(p,os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK)
        actual=os.fstat(fd)
        identity=lambda s:(s.st_dev,s.st_ino,s.st_size,s.st_mtime_ns,s.st_ctime_ns,s.st_nlink)
        if not stat.S_ISREG(actual.st_mode) or actual.st_nlink!=1 or actual.st_size>MAX_INPUT or identity(before)!=identity(actual):
            os.close(fd);raise ValueError('unsafe bounded stdin')
    if fd==0:os.set_inheritable(0,True)
    else:os.dup2(fd,0);os.close(fd)
    os.execve(str(exe),argv,os.environ)

if __name__=='__main__':main()
