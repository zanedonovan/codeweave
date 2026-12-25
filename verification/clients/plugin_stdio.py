#!/usr/bin/env python3
"""Exercise the plugin's published MCP command with the actual candidate binary, without a vendor login."""
import argparse
import json
import os
from pathlib import Path
import selectors
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]


def launch_config(plugin):
    manifests = [
        json.loads((plugin / path).read_text())
        for path in (".codex-plugin/plugin.json", ".antigravity-plugin/plugin.json", "plugin.json")
    ]
    versions = {m["version"] for m in manifests}
    if len(versions) != 1 or any(m["name"] != "codeweave" for m in manifests):
        raise ValueError("client plugin identity/version mismatch")
    # Read only fixed, repository-owned manifests; do not execute arbitrary plugin commands.
    if manifests[0]["mcpServers"] != "./.mcp.json":
        raise ValueError("unexpected Codex server manifest")
    for path in (".mcp.json","mcp_config.json","mcp.json"):
        server = json.loads((plugin / path).read_text())["mcpServers"]["codeweave"]
        if server["command"] != "codeweave" or server["args"] != ["serve","--mcp"] or server.get("type","stdio") != "stdio":
            raise ValueError(f"{path}: expected the local read-only stdio server")
    return versions.pop(), tuple(server["args"])


def launch_binary(binary, alias=None):
    """Keep the caller's validated private launcher path when explicitly requested."""
    resolved = binary.resolve(strict=True)
    if alias is None:
        return resolved
    if (not alias.is_absolute() or alias.name != "codeweave" or not alias.is_symlink()
            or alias.resolve(strict=True) != resolved):
        raise ValueError("launch alias must name the exact requested binary")
    return alias


def smoke(binary, plugin):
    version, args = launch_config(plugin)
    with tempfile.TemporaryDirectory(prefix="codeweave-plugin-") as directory:
        root = Path(directory)
        fixture = root / "controlled-repo"; fixture.mkdir()
        (fixture / "quickstart.py").write_text("def pinned_plugin_demo():\n    return 'native_fixture_741'\n")
        env = dict(PATH=str(binary.parent) + os.pathsep + os.defpath, HOME=str(root),
                   SPANNERCG_DB=str(root/"graph.sqlite"), SPANNERCG_REPO="plugin-smoke",
                   LLVM_PROFILE_FILE=str(root/"%p.profraw"))
        ver = subprocess.check_output([binary,"--version"],env=env,cwd=root,text=True,timeout=10).strip()
        if ver != "codeweave " + version:
            raise ValueError(f"plugin version {version} does not match installed binary {ver}")
        subprocess.run([binary,"index",fixture,"--store-source"],env=env,cwd=root,
                       stdout=subprocess.DEVNULL,check=True,timeout=30)
        with subprocess.Popen([binary,*args],stdin=subprocess.PIPE,stdout=subprocess.PIPE,
                              cwd=root,env=env) as proc, selectors.DefaultSelector() as selector:
            selector.register(proc.stdout,selectors.EVENT_READ)
            def request(method, ident=None, **params):
                msg={"jsonrpc":"2.0","method":method}
                if ident is not None:msg["id"]=ident
                if params:msg["params"]=params
                proc.stdin.write(json.dumps(msg).encode()+b"\n");proc.stdin.flush()
                if ident is None:return
                if not selector.select(15):
                    raise TimeoutError(f"{method} returned no response")
                raw=proc.stdout.readline(2_097_153)
                if not raw or len(raw)>2_097_152 or not raw.endswith(b"\n"):
                    raise ValueError(f"{method}: incomplete/oversized response")
                reply=json.loads(raw)
                if reply.get("id") != ident or "error" in reply:
                    raise ValueError(f"{method}: not a matching success")
                return reply["result"]
            try:
                initialized=request("initialize",1,protocolVersion="2025-06-18",capabilities={},
                                    clientInfo={"name":"packaged-plugin-probe","version":"1"})
                if initialized["protocolVersion"]!="2025-06-18":raise ValueError("wrong negotiated protocol")
                request("notifications/initialized")
                tools=[t["name"] for t in request("tools/list",2)["tools"]]
                if tools!=["spannercg_explore"]:raise ValueError("unexpected default tool surface")
                result=request("tools/call",3,name="spannercg_explore",arguments={"query":"pinned_plugin_demo"})
                if result.get("isError") or "native_fixture_741" not in result["content"][0]["text"]:
                    raise ValueError("fixture source missing from packaged read-only tool")
                proc.stdin.close()
                if proc.wait(timeout=10)!=0:raise ValueError("server did not stop cleanly")
            finally:
                if proc.poll() is None:proc.kill()
    print(f"PASS: plugin {version} -> installed binary -> stdio initialize/list/explore. No agent/model/login.")


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary",type=Path)
    parser.add_argument("--plugin", type=Path, default=ROOT/"plugin", help="matching installed or source plugin directory")
    parser.add_argument("--launch-alias", type=Path, help="explicit private codeweave alias to the exact binary")
    opt=parser.parse_args()
    smoke(launch_binary(opt.binary, opt.launch_alias), opt.plugin.resolve(strict=True))
