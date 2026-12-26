SWIFT='4fbdd56170d78401fb39dd77cea4fe33e793ca8e381b3f0b1b55523b2277c8ff'
MASK='7049901f1f4f995b94da6683cf3be54ca072b27a8ad5ea714d13ca86186e63c0'
SHARDS={
    'swift-objc-spellings':('swift-objc-bridge',[21,25,30,34,41,47,53,59,63,67,73,77,85,92,99,109,113,117,123,127,131,138,142,148,152,156,160,168,174,178,182,186,190,194],'828fb99b65c90d354893397adee882209d4cbe6b5c5c6de41bca5f7560f084d6','../src/resolution/swift-objc-bridge'),
    'source-comment-mask':('strip-comments',[13,20,31,37,44,52,58,68,76,83,91,99,106,114,122,130,137],'a5e76cf104f03d7ed49764a3581d6aa4cdfc6267d080dae4f271e19c7922dac2','../src/resolution/strip-comments'),
}
def profiles():
    seen=set();out={}
    for name,(file,lines,digest,alias) in SHARDS.items():
        keys={(file,n) for n in lines}
        if lines!=sorted(set(lines)) or seen.intersection(keys):raise ValueError('duplicate/noncanonical utility declaration')
        seen.update(keys)
        out[name]=dict(subject='library-probe',family='source-utility',runner='quality/source_utility_runner.py',selector='quality/phase16_sites.cjs',sources={file:SWIFT if file=='swift-objc-bridge' else MASK},manifest=digest,count=len(lines),declarations=len(lines),sites={file:lines},aliases=(alias,),drivers=['quality/source_utility_shards.py','quality/source_utility_audit.cjs','quality/source_utility_adapter.mjs','quality/library_probe.py'],copies={'adapter.mjs':'quality/source_utility_adapter.mjs'})
    if len(seen)!=51:raise ValueError('changed utility census')
    return out
