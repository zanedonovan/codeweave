#!/usr/bin/env python3
"""Real loopback HTTP + stdio remote bridge; no Internet, no credentials required.
Usage: python3 crates/cli/tests/smoke_http.py target/debug/spannercg
"""
import json
import os
import pathlib
import re
import secrets
import signal
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request

def run(binary):
    with tempfile.TemporaryDirectory() as tmp:
        base=pathlib.Path(tmp)
        checkout=base/"repo"; checkout.mkdir()
        (checkout/"calc.py").write_text("def calculate_total():\n    return 'shared fixture source'\n")
        db=base/"graph.db"; token=secrets.token_urlsafe(32)
        token_file=base/"reader.token"
        fd=os.open(token_file,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
        with os.fdopen(fd,"w") as f: f.write(token+"\n")
        subprocess.run([binary,"--db",db,"--repo","sample","index",checkout,"--store-source"],check=True,capture_output=True,timeout=60)
        server=subprocess.Popen([binary,"--db",db,"http","--dashboard","--listen","127.0.0.1:0","--token-file",token_file,"--tools","all"],stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,text=True)
        try:
            line=server.stderr.readline()
            m=re.search(r"http://127\.0\.0\.1:\d+/mcp",line)
            if not m: raise RuntimeError(f"server did not start: {line}{server.stderr.read(1024)}")
            url=m.group()
            reqs=[{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"fixture","version":"1"}}},
                  {"jsonrpc":"2.0","method":"notifications/initialized"},{"jsonrpc":"2.0","id":2,"method":"tools/list"},
                  {"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"spannercg_explore","arguments":{"repo":"sample","query":"calculate_total"}}}]
            def post(msg,auth):
                q=urllib.request.Request(url,data=json.dumps(msg).encode(),headers={"Content-Type":"application/json","Authorization":"Bearer "+auth,"Accept":"application/json, text/event-stream"})
                with urllib.request.urlopen(q,timeout=5) as r: return r.status,r.read()
            try: post(reqs[0],"wrong")
            except urllib.error.HTTPError as err: assert err.code==401
            else: raise AssertionError("unauthorized request succeeded")
            assert post(reqs[1],token)==(202,b"")
            for transport_url in [url, url+"/sse"]:
                with subprocess.Popen([binary,"connect","--url",transport_url,"--token-file",token_file],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True) as bridge:
                    out=[]
                    try:
                        for msg in reqs:
                            bridge.stdin.write(json.dumps(msg)+"\n"); bridge.stdin.flush()
                            if "id" in msg:
                                line=bridge.stdout.readline()
                                assert line, "SDK bridge closed"
                                out.append(json.loads(line))
                        assert [m["id"] for m in out]==[1,2,3], out
                        assert out[0]["result"]["protocolVersion"]=="2025-06-18", out
                        assert len(out[1]["result"]["tools"])==9
                        assert out[2]["result"]["isError"] is False and "shared fixture source" in out[2]["result"]["content"][0]["text"]
                    finally:
                        bridge.stdin.close()
                        if bridge.poll() is None: bridge.wait(timeout=10)
                        assert token not in json.dumps(out)+bridge.stderr.read()
            req=urllib.request.Request(url.replace("/mcp","/dashboard?q=calculate_total&repo=sample"),headers={"Authorization":"Bearer "+token})
            with urllib.request.urlopen(req,timeout=5) as r: assert b"calculate_total" in r.read()
            print("PASS: real CLI index → authenticated loopback HTTP MCP → second-process stdio bridge → explore. Dashboard and rejected wrong token verified.")
        finally:
            if server.poll() is None:
                server.send_signal(signal.SIGINT)
            try:
                assert server.wait(timeout=5) == 0, "server did not stop gracefully"
            except subprocess.TimeoutExpired:
                server.kill(); server.wait()
                raise
        # Default server really has no dashboard route (even with a valid token).
        with subprocess.Popen([binary,"--db",db,"http","--listen","127.0.0.1:0","--token-file",token_file],
                              stdout=subprocess.DEVNULL,stderr=subprocess.PIPE,text=True) as private:
            try:
                line=private.stderr.readline()
                endpoint=re.search(r"http://127\.0\.0\.1:\d+/mcp",line)
                assert endpoint, "default server did not start"
                request=urllib.request.Request(endpoint.group().replace("/mcp","/dashboard"),
                    headers={"Authorization":"Bearer "+token})
                try: urllib.request.urlopen(request,timeout=5)
                except urllib.error.HTTPError as error: assert error.code==404
                else: raise AssertionError("dashboard is unexpectedly enabled by default")
            finally:
                if private.poll() is None: private.send_signal(signal.SIGINT)
                try: assert private.wait(timeout=5)==0
                except subprocess.TimeoutExpired: private.kill(); private.wait(); raise
if __name__=="__main__":run(str(pathlib.Path(sys.argv[1]).resolve()))

