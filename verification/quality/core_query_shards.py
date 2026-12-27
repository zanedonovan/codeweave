"""Original source-only core query/sdk declarations; separate held subject."""
SHARDS={
 'query-grammar':('search-query-parser',[19,28,34,41,46,52,58,64,71,77,84,91,97,105,109,113,117,121,127,131,136,142,146],'69a0ebd7b0787c074226dc779dfe7fccc4d35b645c1797448f65432a1a833ca6','591caaf81f412fce6ad3088c755096171c944cee6fa9ec1058dcc0abb183b9bb',('../src/search/query-parser',)),
 'identifier-words':('identifier-segments',[18,23,28,33,40,48,54,59,65,75,81,87,92,97,102,107],'07f94278f073ed464a010e0fa9cfc1a91c7a26816137a396793671f56e4d18de','c72c46fa302229a9ccb110cd6d291489f45d0487018cfb604bdec6bb31b166a3',('../src/search/identifier-segments',)),
 'context-query-ranking':('context-ranking',[30,36,41,56,62,67,92,102,107],'ec7af24498b2fe09c34df98492bb34c610fa346c03c01d820a6ae81396d09e02','76d72828522ba43dab501f29425fa210bde9f55e569723bb68bef1894241b03b',('../src/index','../src/context','../src/search/query-utils')),
 'dynamic-syntax-scan':('dynamic-boundaries',[32,42,50,61,66,73,84,92,101,112,125],'3330e3e039c7b1e0e5d24c62ea3c78930d4ed5ab42220067300439d059e70394','d563a84a41f6a52b3bbaad4244c50c682d28e4127d42c6301fb58a1a6071f63f',('../src/index','../src/mcp/tools','../src/mcp/dynamic-boundaries')),
 'query-spelling':('explore-output-budget',[267,275,285],'a9a7911ec121fe955b68f3ac2e7af221238f4d3c5f3013e0097a82b7f31b38e7','3c55f3c4bb65610b64abc732280f79d747b2e5bb8d89b3771baa5bb766ee862b',('../src/mcp/tools','../src/index')),
 'prompt-intent-shapes':('frontload-hook',[141,149,157,164,171,176,187,196,201,221,229,237,243,252,269,284,292,299,308,313,319,325],'268565ca8aaec0ebfa7eb256219ed8af96895d84c018f2651273407689d03613','3f98e54264f893001e3943a27db3486541e3b4c4b5f8177921bcb61465abf87a',('../src/directory',)),
 'portal-lexical-helpers':('portal-code-search',[42,47,54,64,71,78],'c1d5c74c5a1680432e1f49490e87b92d8c46bf07e4ac3cbc353994800143fda6','529b7bf832148442d1ca2be99d1fec10df31bc5ed0fa7428cb1a9e5df3d015bc',('../src/portal/code-search',)),
 'generated-path-hints':('generated-detection',[21,32,37,48],'794e69238a8eda0ebf60b7bb2ff9efa2718005c7afc1fb972ea1b54e8944bc19','f4dc3a6eed3e3977120c4ef81c458be6c896764c92f0b5f7c99f5fd2d4ad4498',('../src/extraction/generated-detection',)),
 'test-path-hints':('is-test-file',[24,31,36,47,56],'dc421cec8a15a4643df1d959aeb31d59ec321e7e6062fe887b1b4e2f7c065c79','4755bcf2844665f4e636aae8eba0ed1d06ead280bbb8ffafc2498d2b92443580',('../src/search/query-utils',)),
}
def profiles():
    seen=set();out={}
    for name,(file,lines,source,digest,aliases) in SHARDS.items():
        keys={(file,n) for n in lines}
        if lines!=sorted(set(lines)) or seen.intersection(keys):raise ValueError('duplicate/noncanonical core declaration')
        seen.update(keys)
        out[name]=dict(subject='core-query-probe',runner='quality/core_query_runner.py',selector='quality/phase16_sites.cjs',sources={file:source},manifest=digest,count=len(lines),declarations=len(lines),sites={file:lines},aliases=aliases,drivers=['quality/core_query_shards.py','quality/core_query_audit.cjs','quality/core_query_adapter.mjs','quality/core_query_probe.py','quality/library_probe.py'],copies={'adapter.mjs':'quality/core_query_adapter.mjs'})
    if len(seen)!=99:raise ValueError('changed core query census')
    return out
