"""Pinned original source-local library profiles; static selection is not evidence."""
SOURCE='1627d502549b9ceafef84310977c4a925862ac429c689eb78621542aec84eb5a'
SHARDS={
    'extract-imports': ([2092,2102,2113,2123,2132,2144,2161,2172,2183,2195,2204,2214,2225,2240,2250,2260,2272,2282,2293,2302,2311,2324,2337,2358,2372,2386,2402,2412,2422,2431,2450,2460,2470,2480,2499,2509,2519,2529,2538,2557,2567,2576,2586,2596,2615,2624,2634,2644,2656,2673,2688,2699,2712,2722,2731,2741,2749,2768,2800,2832,2846,2856,2877,2900,2941,2971,3087,3157,3220,3281,3365,3382,3448,3562,3586,3624,3635,3673,3707,3721,3741,3765], 'd0f41b2dc6275365eb52a888016f5b92f6f995c5af675b3973606f39d13752e0'),
    'extract-cpp-more': ([3788,3795,3823,3831,3836,3855,3862,3868,3888,3892,3896,3907,3918,3930,3939,3958,3964,3971,3979,3992,4021,4042,4052,4065,4090,4132,4185,4210,4249,4254,4260,4268,4276,4286,4295,4304,4313,4330,4341,4353,4363,4372,4382,4399,4410,4420,4430,4440,4449,4474], 'e29d883d7a2aeed7c1a0599a709f0508ab9d0c6bb63cb604ca5f68b54735cfe6'),
    'extract-dialects': ([7311,7324,7336,7347,7361,7374,7386,7399,7412,7423,7433,7442,7456,7468,7485,7498,7510,7524,7535,7548,7561,8114,8126,8140,8155,8168,8190,8201,8221,8233,8250,8269,8324,8347,8355,8363,8392,8397,8471,8482,8494,8510,8534,8542,8553,8565,8572,8585,8620,8634,8649,8671,8688,8747,8937,9087,9099,9119,9137,9159], '30eff6a3e0b561f5918e21e289359219c86e0efed0e91952d7fa04a36a5c8600'),
    'extract-cfml-iac-ark': ([9181,9209,9242,9277,9285,9300,9313,9328,9354,9361,9367,9378,9386,9395,9409,9426,9446,9466,9491,9500,9509,9521,9535,10496,10509,10524,10534,10548,10560,10573,10585,10601,10612,10632,10644,10655,10671,10701,10721,10737,10770,10791,10818,10836,10847,10858,10870,10931,10939,10950,10958,10970,11018,11023,11035,11063,11090,11095,11100,11109,11122,11157], '30b9593649f7266dc169493dd4877fba64d592b1434e4000b31d4c580156edf9'),
}
OBJECT_NAME='extract-object-literal-methods'
OBJECT_FILE='object-literal-methods'
OBJECT_SOURCE='3d4ac04efe47e58a16cfef2f667a820bebac98aa78652c7365a2fc38fe1fb83b'
OBJECT_LINES=(40,75,94,110,120)
OBJECT_MANIFEST='c1d83e4c89f22308ccc547c52928dfb039fbe9f5608842b4883744b41f818d2f'
ALIASES=('../src/extraction/languages/c-cpp','../src/extraction/tree-sitter','../src/extraction/grammars','../src/extraction','../src/utils','../src')
def profile(file,source,lines,digest):
    return dict(subject='library-probe',runner='quality/extraction_shard_runner.py',selector='quality/phase16_sites.cjs',sources={file:source},manifest=digest,count=len(lines),declarations=len(lines),sites={file:lines},aliases=ALIASES,drivers=['quality/extraction_shards.py','quality/library_probe.py','quality/extraction_shard_audit.cjs','extended_bodies/extract-adapter.mjs','extraction_bodies/adapter.mjs'],copies={'adapter.mjs':'extended_bodies/extract-adapter.mjs','source-core.mjs':'extraction_bodies/adapter.mjs'})
def profiles():
    seen=set();out={}
    for name,(lines,digest) in SHARDS.items():
        if lines!=sorted(set(lines)) or seen.intersection(lines):raise ValueError('duplicate/noncanonical extraction selection')
        seen.update(lines)
        out[name]=profile('extraction',SOURCE,lines,digest)
    if len(seen)!=254:raise ValueError('changed extraction shard census')
    if OBJECT_NAME in out or OBJECT_LINES!=(40,75,94,110,120):raise ValueError('changed object-literal extraction selection')
    out[OBJECT_NAME]=profile(OBJECT_FILE,OBJECT_SOURCE,list(OBJECT_LINES),OBJECT_MANIFEST)
    return out
