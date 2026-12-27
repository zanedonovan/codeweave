"""Public archived MCP navigation, ordinary JSON/no retained source; no new producer."""
NODE='public-mcp-file-views'
EXPLORE='public-mcp-explore-ranking'
DYNAMIC='public-mcp-dynamic-boundaries'
BUDGET='public-mcp-explore-budget'
LOOKUP='public-mcp-symbol-lookup'
ADAPTIVE='public-mcp-adaptive-explore-sizing'
EXTRA=(LOOKUP,ADAPTIVE)
COUNT_NAME='public-mcp-assertions.jsonl'
TRACE_NAME='public-mcp-trace.jsonl'
HELPER_ASSERTIONS={('explore-nl-stopword-collision.test.ts',n):1 for n in (109,120,128)}
# The original assertion only searches for a Markdown bullet. A compact JSON
# pass is not a meaningful accepted pair without a separate reviewed criterion.
PRESENTATION_ONLY={
 ('explore-blast-radius.test.ts',117):'absence of a Markdown bullet does not qualify compact JSON',
 ('dynamic-boundaries.test.ts',394):'absence of a Markdown dispatch heading does not qualify compact JSON',
 ('explore-output-budget.test.ts',204):'absence of Markdown budget text does not qualify compact JSON',
 ('explore-output-budget.test.ts',230):'absence of numbered Markdown lines does not qualify compact JSON',
 ('explore-output-budget.test.ts',243):'absence of Markdown omission markers does not qualify compact JSON',
 ('explore-output-budget.test.ts',252):'a matching signature without retained source is not proof of an uncropped method body',
}
SOURCES={
 'symbol-lookup':('2cd56c2af2a64eb90111b69f2e7fc121946abbb62ad6d10d00b5b4374fb91fbd',[109,117,126,133,139,145,152,161,166,211,218]),
 'adaptive-explore-sizing':('8b7683cb004e4bc296e70e188f4e8097d5ca7db5067891fdbe110b430c191438',[291,312,323,333,354,372,390]),
 'node-file-view':('9b9b395f3fd383ce7c1ae4b8d9e3fffc85c44f56213cf9aa643efa8296523f2a',[66,76,82,90,95,102,108,116,122]),
 'explore-blast-radius':('87f176f6acc89b4bbd58271e3f141d7d71777cfddb0cc92a81eeff905b8a07be',[84,97,108,117]),
 'explore-corroboration-ranking':('28249883456fab5d8a676e66ba16037c3c06763378e19f849e36329860d74c22',[110,120]),
 'explore-nl-stopword-collision':('27b0eaa09a44c9f64d3ba3286d5001cbe6620529a5f3130b7ca9e8bd04477cb5',[109,120,128]),
 'field-name-retrieval':('1ce91d4ef62ce075c63310617ed8b5d26254d9f3e41375892512995161f9359a',[89,103]),
 'dynamic-boundaries':('3330e3e039c7b1e0e5d24c62ea3c78930d4ed5ab42220067300439d059e70394',[160,192,215,235,272,287,365,379,394]),
 'explore-output-budget':('a9a7911ec121fe955b68f3ac2e7af221238f4d3c5f3013e0097a82b7f31b38e7',[204,212,222,230,243,252]),
}
GROUPS={LOOKUP:(('symbol-lookup',),'c0624d46853483596fbbb72d3fa294d7fc796127f91b2e873a0bf91c567c8747'),
 ADAPTIVE:(('adaptive-explore-sizing',),'3c943ba5b96dc874042919b1e58c9a72049a843cca2f4d854f09d72bf0449a91'),
 NODE:(('node-file-view',),'b60fe1419767b932c4fbf3f5ea2ab273717dbaa071886b0be6938bf6eb9aba64'),
 EXPLORE:(('explore-blast-radius','explore-corroboration-ranking','explore-nl-stopword-collision','field-name-retrieval'),'5a500963b61b2a0223f87826b825b3e2f173cc451a8cc0673e57c1b4d8251690'),
 DYNAMIC:(('dynamic-boundaries',),'d9c2077e79bd2db10268408fe09f4befff06bfcf2e88f6ddda8bb9bb6e4dc590'),
 BUDGET:(('explore-output-budget',),'10c68eb68d38cc6445f9e22569576fb3b39a020eeffb5f4eb268d22e59234aa0')}
SCOPE='archive-cli; actual public MCP node/explore; ordinary compact JSON, no retained source'
def profiles():
    out={}
    for name,(files,manifest) in GROUPS.items():
        lines={f:SOURCES[f][1] for f in files}
        count=sum(map(len,lines.values()))
        copies={'adapter.mjs':'quality/public_mcp_adapter.mjs',
                'public-mcp-state.mjs':'quality/public-mcp-state.mjs'}
        if name in EXTRA:
            copies['adapter.mjs']='quality/public_mcp_extra_adapter.mjs'
            copies['public-mcp-core.mjs']='quality/public_mcp_adapter.mjs'
        out[name]=dict(subject='archive-cli',family=name,runner='quality/public_mcp_runner.py',
            selector='quality/phase16_sites.cjs',sources={f:SOURCES[f][0] for f in files},
            sites=lines,manifest=manifest,count=count,declarations=count,scope=SCOPE,
            aliases=('../src/index','../src/mcp/tools')+(('../src/mcp/dynamic-boundaries',) if name==DYNAMIC else ())+(('../src/extraction/grammars',) if name==LOOKUP else ()),
            drivers=['quality/public_mcp_profiles.py','quality/public_mcp_lane.py',
                     'quality/public_mcp_audit.cjs','quality/public_mcp_assertions.mjs',
                     'quality/context_archive_lane.py','quality/public_mcp_extra_manifest.py',*(['quality/public_mcp_extra_audit.cjs','quality/test_declarations.cjs'] if name in EXTRA else []),*copies.values()],copies=copies)
    return out
