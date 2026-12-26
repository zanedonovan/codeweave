"""Original local project graph body selectors, archive CLI subject only."""
EXTRACT='1627d502549b9ceafef84310977c4a925862ac429c689eb78621542aec84eb5a'
RESOLVE='ed1ba17aa8a0cf147176d820688ee300528272cd55a160c23a030c818884ec99'
SHARDS={
  'graph-impact': ('extraction',[5193,5272,5330,5411,5497,5543,5603,5666,5738,5781,5819,5861,5908,5935,5962,6005,6045,6060,6088,6122,6155,6196,6224,6262,6294,6332,6373,6408,6438,6480,6523,6560,6596],'cfa59464f05495b991d0374d2f66af3c473293898ec7a533fe5499f94b54a186'),
  'graph-dependencies': ('extraction',[8698,8722,8764,8782,8802,8828,8845,8865,8893,8911,8943,8977,8992,9009,9025,9046,9067],'b1515deb8c71bc65b9428a22033ac39092819490ba52a9d490e4721ad91cb950'),
  'graph-resolution-integration': ('resolution',[916,962,992,1031,1068,1108,1164,1204,1254,1312,1372,1430,1483,1518,1610,1681,1716,2809],'a3a05d955f4a5631939c0ce940867ce0de05009d94f9cc1c9b591f3819fda925'),
  'graph-resolution-php-sql': ('resolution',[3286,3323,3357],'81348b47f23176c577845578ab8373b28248f3a5dc424ba3ae55b7926451d081'),
}
E_ALIASES=('../src/extraction/languages/c-cpp','../src/extraction/grammars','../src/extraction','../src/utils','../src')
R_ALIASES=('../src/resolution/name-matcher','../src/resolution/import-resolver','../src/resolution/frameworks','../src/resolution/types','../src/resolution','../src/db/queries','../src/db','../src/types','../src')
def profiles():
    seen=set();out={}
    for name,(file,lines,digest) in SHARDS.items():
        keys={(file,n) for n in lines}
        if lines!=sorted(set(lines)) or seen.intersection(keys):raise ValueError('duplicate/noncanonical graph declaration')
        seen.update(keys)
        p=dict(subject='archive-cli',runner='quality/graph_archive_runner.py',selector='quality/phase16_sites.cjs',sources={file:EXTRACT if file=='extraction' else RESOLVE},manifest=digest,count=len(lines),declarations=len(lines),sites={file:lines},aliases=E_ALIASES if file=='extraction' else R_ALIASES,drivers=['quality/graph_archive_profiles.py','quality/graph_archive_audit.cjs','quality/graph_archive_adapter.mjs','resolution_bodies/adapter.mjs'],copies={'adapter.mjs':'quality/graph_archive_adapter.mjs','resolution-base.mjs':'resolution_bodies/adapter.mjs'})
        if 962 in lines and file=='resolution':p['unsupported_contracts']={('resolution.test.ts',962):'explicit second resolution pass reports total: no corresponding public native pass/statistics contract'}
        out[name]=p
    if len(seen)!=71:raise ValueError('changed graph archive census')
    return out
