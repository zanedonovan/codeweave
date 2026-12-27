"""A request/response client, only for original in-process ToolHandler calls. Child-process tests bypass this helper."""
import json,os,selectors,subprocess,sys
def exchange(command,frames,*,env=None,cwd=None,spawn=None):
    # Optional process observation leaves the ordinary transport unchanged.
    p=(subprocess.Popen if spawn is None else spawn)(command,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env,cwd=cwd,bufsize=0)
    try:
        replies=[]
        with selectors.DefaultSelector() as s:
            s.register(p.stdout,selectors.EVENT_READ)
            for msg in frames:
                p.stdin.write(json.dumps({'jsonrpc':'2.0',**msg},ensure_ascii=False).encode()+b'\n');p.stdin.flush()
                if 'id' not in msg:continue
                if not s.select(12):raise TimeoutError('no MCP reply')
                r=json.loads(p.stdout.readline(2_097_154))
                if r.get('id')!=msg['id']:raise ValueError('incorrect reply ID')
                replies.append(r)
        p.stdin.close()
        if p.wait(timeout=6)!=0:raise ValueError('unclean stdio exit')
        return replies
    finally:
        if p.poll() is None:p.kill()
        p.wait()
if __name__=='__main__':
    d=json.load(sys.stdin);print(json.dumps(exchange([os.environ['CODEWEAVE_BODY_BINARY'],*d['argv']],d['frames'])))
