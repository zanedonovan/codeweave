"""Original source-indexed framework graph shards; packaged archive CLI only."""
SHARDS={
 'framework-project-graph':('frameworks-integration',[28,76,123,172,221,277,327,408,475,539,637,695,713,749,782,803,824,877,948,1002,1055,1141,1237],'0d0c1e3e000cdfac19a0ed9a2527d7fa58d200c78b7ca403b84373f482e0d117','e288e93e1c78bef11048f06e19ac2aad42c27273a7c1a4a63d378819b7120e84',('../src/extraction/grammars','../src')),
 'cfml-inheritance-graph':('cfml-inheritance-resolution',[61,68,77,84,93,101,110,117,124,131],'499c51922e334b91f51ffa4b7906610945defd504b915361719357bcffb6f3e4','0775e7f3d530d73dd9c70bc67634e20a20a009e47a5e9ce8a072aa0bfb4c94bc',('../src',)),
 'cfml-receiver-graph':('cfml-receiver-inference',[69,79,99,118,132,148,166,181],'59b247c50d533802e42f2023b31a931d3eed404ebd64430871021044cb45c8b5','9878ec3a0cda853865f58a0fd1e0e0e28a88ca1aebabadf08c83dcba2365d3b2',('../src',)),
 'php-property-graph':('php-property-receiver-resolution',[79,91,104,116,132,151,166,180,199,221,240,256,277,290],'64b3d8d68664af000f1748ee1d8bfc3989cb063ac36b7ea7794450e8c5ba30a3','fe451719f01ac8146fccef09ac4a2b6bb18102715a34dd53e8e3e3616824ce92',('../src/resolution/name-matcher','../src/resolution/types','../src/resolution','../src/types','../src')),
 'c-pointer-dispatch-graph':('c-fnptr-synthesizer',[60,84,97,122,137,151,164,194,225,253,287,311,336,363],'0d9e79874d62afe663246cc0b7bce6f28fee3db912332b884e7a30d465644d37','b394a3fbedfea0b3bb56d50db438e140773a5d665ad4278ef64b75379153b505',('../src',)),
}
def profiles():
    seen=set();out={}
    for name,(file,lines,source,digest,aliases) in SHARDS.items():
        keys={(file,n) for n in lines}
        if lines!=sorted(set(lines)) or seen.intersection(keys):raise ValueError('duplicate/noncanonical framework project declaration')
        seen.update(keys)
        out[name]=dict(subject='archive-cli',family='framework-graph',runner='quality/framework_archive_runner.py',selector='quality/phase16_sites.cjs',sources={file:source},manifest=digest,count=len(lines),declarations=len(lines),sites={file:lines},aliases=aliases,drivers=['quality/framework_archive_profiles.py','quality/framework_archive_audit.cjs','quality/framework_archive_adapter.mjs','quality/graph_archive_adapter.mjs','resolution_bodies/adapter.mjs'],copies={'adapter.mjs':'quality/framework_archive_adapter.mjs','graph-base.mjs':'quality/graph_archive_adapter.mjs','resolution-base.mjs':'resolution_bodies/adapter.mjs'})
    if len(seen)!=69:raise ValueError('changed framework project census')
    return out
