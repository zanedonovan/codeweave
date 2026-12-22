"""One real stdio endpoint per TS method; return its unmodified success or protocol error."""
import json
import os
from pathlib import Path
import subprocess
import sys

def main():
    request = json.load(sys.stdin)
    p = subprocess.Popen([os.environ['CODEWEAVE_BODY_BINARY'], '--db', request['db'], '--repo', 'fixture',
                          'serve', '--mcp', *request['flags']], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                         stderr=subprocess.DEVNULL, bufsize=0)
    def send(method, params, i=None):
        msg = dict(jsonrpc='2.0', method=method, params=params)
        if i is not None: msg['id'] = i
        p.stdin.write(json.dumps(msg).encode()+b'\n')
        p.stdin.flush()
        if i is None: return
        line = p.stdout.readline(2_097_154)
        if not line.endswith(b'\n'): raise ValueError('incomplete wire reply')
        frame = json.loads(line)
        if frame.get('id') != i: raise ValueError('unexpected response identity')
        return frame
    try:
        proto = '2025-11-25'
        hello = send('initialize',dict(protocolVersion=proto,capabilities={},clientInfo=dict(name='original-body-bridge',version='1')),1)
        if hello.get('result',{}).get('protocolVersion')!=proto: raise ValueError('protocol not initialized')
        send('notifications/initialized',{})
        frame = send(request['method'],request['params'],2)
        print(json.dumps(frame))
        p.stdin.close()
        if p.wait(timeout=5): raise ValueError('stdio shutdown failed')
    finally:
        if p.poll() is None: p.kill()
        p.wait()
if __name__ == '__main__':main()
