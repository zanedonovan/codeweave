"""Public archived MCP navigation, ordinary JSON/no retained source; no new producer."""
NODE='public-mcp-file-views'
EXPLORE='public-mcp-explore-ranking'
COUNT_NAME='public-mcp-assertions.jsonl'
TRACE_NAME='public-mcp-trace.jsonl'
HELPER_ASSERTIONS={('explore-nl-stopword-collision.test.ts',n):1 for n in (109,120,128)}
# The original assertion only searches for a Markdown bullet. A compact JSON
# pass is not a meaningful accepted pair without a separate reviewed criterion.
PRESENTATION_ONLY={('explore-blast-radius.test.ts',117):'absence of a Markdown bullet does not qualify compact JSON'}
SOURCES={
 'node-file-view':('9b9b395f3fd383ce7c1ae4b8d9e3fffc85c44f56213cf9aa643efa8296523f2a',[66,76,82,90,95,102,108,116,122]),
 'explore-blast-radius':('87f176f6acc89b4bbd58271e3f141d7d71777cfddb0cc92a81eeff905b8a07be',[84,97,108,117]),
 'explore-corroboration-ranking':('28249883456fab5d8a676e66ba16037c3c06763378e19f849e36329860d74c22',[110,120]),
 'explore-nl-stopword-collision':('27b0eaa09a44c9f64d3ba3286d5001cbe6620529a5f3130b7ca9e8bd04477cb5',[109,120,128]),
 'field-name-retrieval':('1ce91d4ef62ce075c63310617ed8b5d26254d9f3e41375892512995161f9359a',[89,103]),
}
GROUPS={NODE:(('node-file-view',),'b60fe1419767b932c4fbf3f5ea2ab273717dbaa071886b0be6938bf6eb9aba64'),
 EXPLORE:(tuple(k for k in SOURCES if k!='node-file-view'),'5a500963b61b2a0223f87826b825b3e2f173cc451a8cc0673e57c1b4d8251690')}
SCOPE='archive-cli; actual public MCP node/explore; ordinary compact JSON, no retained source'
def profiles():
    out={}
    for name,(files,manifest) in GROUPS.items():
        lines={f:SOURCES[f][1] for f in files}
        count=sum(map(len,lines.values()))
        copies={'adapter.mjs':'quality/public_mcp_adapter.mjs',
                'public-mcp-state.mjs':'quality/public-mcp-state.mjs'}
        out[name]=dict(subject='archive-cli',family=name,runner='quality/public_mcp_runner.py',
            selector='quality/phase16_sites.cjs',sources={f:SOURCES[f][0] for f in files},
            sites=lines,manifest=manifest,count=count,declarations=count,scope=SCOPE,
            aliases=('../src/index','../src/mcp/tools'),
            drivers=['quality/public_mcp_profiles.py','quality/public_mcp_lane.py',
                     'quality/public_mcp_audit.cjs','quality/public_mcp_assertions.mjs',
                     'quality/context_archive_lane.py',*copies.values()],copies=copies)
    return out
