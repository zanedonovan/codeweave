FRAMEWORK='2b6550c7537f3d3f763bef460f6a925ac81836d64eda3796c4815cea8cec4c2a'
DRUPAL='29a024a32873bc34301d19d06c6bf673d69d56e1e45ec8128293d6361606a231'
SHARDS={
  'routes-python-js':('frameworks',[52,71,78,84,93,100,111,124,135,147,160,171,183,194,205,216,235,243,251,261,278,291,304,321,341,357,369,384,400,413,425],'38d798df02b54e1cef91c36fd7603c7ce8551c0bd843ece463031b42478b1cc6'),
  'routes-rest-go-rust':('frameworks',[807,814,820,831,838,848,860,873,895,915,921,933,940,946,954,968,978,989,999,1016,1025,1034,1042,1052,1061,1068,1078,1091,1098,1105],'a772fc48bde77823d0cbe4a4e9c56b40601ecc6fce7fc1a160048ad11258f70e'),
  'routes-ui-comments':('frameworks',[1423,1440,1447,1471,1478,1490,1498,1506,1513,1524,1536,1547,1551,1556,1561,1566,1572,1618,1633,1648,1665,1676,1688,1701,1717,1728,1739,1755,1766],'a8d0e4fb228ef85d3fa72f62d11cc0e8bc6ecc8725c43f28b3c62680c60fa33a'),
  'routes-drupal-source':('drupal',[52,67,77,89,94,99,113,124,134,140,161,171,181,193,213,239,254,269,278,293,314,331,343,360,377],'cf72ecfd6f8f96c405c8d336114aab7422c54d6c47ef4f43c09043851fd4db8b'),
}
FRAMEWORK_ALIASES=tuple('../src/resolution/frameworks/'+n for n in ('python','express','nestjs','laravel','ruby','java','play','go','goframe','rust','csharp','swift','react','svelte','astro'))+('../src/resolution/frameworks','../src/resolution/types','../src/extraction/grammars','../src/types')
DRUPAL_ALIASES=('../src/resolution/frameworks/drupal','../src/resolution/types','../src/extraction/grammars','../src')
def profiles():
    seen=set();out={}
    for name,(file,lines,digest) in SHARDS.items():
        keys={(file,n) for n in lines}
        if lines!=sorted(set(lines)) or seen.intersection(keys):raise ValueError('duplicate/noncanonical route declaration')
        seen.update(keys)
        out[name]=dict(subject='route-probe',runner='quality/route_shard_runner.py',selector='quality/phase16_sites.cjs',sources={file:FRAMEWORK if file=='frameworks' else DRUPAL},manifest=digest,count=len(lines),declarations=len(lines),sites={file:lines},aliases=FRAMEWORK_ALIASES if file=='frameworks' else DRUPAL_ALIASES,drivers=['quality/route_shards.py','quality/route_probe.py','quality/library_probe.py','quality/route_shard_audit.cjs','quality/route_adapter.mjs'],copies={'adapter.mjs':'quality/route_adapter.mjs'})
    if len(seen)!=115:raise ValueError('changed route census')
    return out
