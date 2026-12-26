"""Original C-family normalization and source parser SDK declarations."""
EXTRACTION='1627d502549b9ceafef84310977c4a925862ac429c689eb78621542aec84eb5a'
CPP='005ca650d3669cc01b7fe0ed8287e2860402105da86970a6ecefd4dcc288ea44'
E_ALIASES=('../src/extraction/languages/c-cpp','../src/extraction/grammars','../src/extraction','../src/utils','../src')
SHARDS={
 'cpp-normalizer-utilities':('extraction',[2987,3008,3117,3137,3185,3200,3243,3256,3268,3301,3315,3493,3521,3555,3998,4027,4116,4156],EXTRACTION,'154d1a84c01c86d15bf817e096cac3990000eb3e398ff397270bd7a7b18bdabe',E_ALIASES),
 'c-preparse-utilities':('extraction',[11178,11208,11226,11252,11265,11291,11316,11352,11373,11391,11400,11411,11432,11456],EXTRACTION,'f77a958dcc11ec42a3b2e93eb21ece6ac884bae11d986f1beccfec231d3aec4e',E_ALIASES),
 'language-mode-utilities':('extraction',[193,200,4483,7317,8119,8226,8408,8475,9092,9248,9977,10502,10897],EXTRACTION,'080f60046051d733d9616b86df0a1f91c03369b5f29b867a033b3ecb2dd3c61c',E_ALIASES),
 'cpp-defusal-utilities':('cpp-preparse-defusal',[61,67,77,83,98,128,139,146,175,191,220],CPP,'66c56dfca4eae361391a0c03d4a6d8279a6f7ba9988a121d7b21a0cba9d5f3fc',('../src/extraction/grammars','../src/extraction','../src/types')),
}
def profiles():
    seen=set();out={}
    for name,(file,lines,source,digest,aliases) in SHARDS.items():
        keys={(file,n) for n in lines}
        if lines!=sorted(set(lines)) or seen.intersection(keys):raise ValueError('duplicate/noncanonical preparse declaration')
        seen.update(keys)
        out[name]=dict(subject='library-probe',family='preparse-utility',runner='quality/preparse_utility_runner.py',selector='quality/phase16_sites.cjs',sources={file:source},manifest=digest,count=len(lines),declarations=len(lines),sites={file:lines},aliases=aliases,drivers=['quality/preparse_utility_shards.py','quality/preparse_utility_audit.cjs','quality/preparse_utility_adapter.mjs','quality/library_probe.py'],copies={'adapter.mjs':'quality/preparse_utility_adapter.mjs'})
    if len(seen)!=56:raise ValueError('changed preparse census')
    return out
