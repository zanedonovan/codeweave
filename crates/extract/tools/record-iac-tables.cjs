// Dev-only oracle, analogous to upstream kernel-grammar-parity.test.ts. No Node at runtime.
const fs=require('node:fs'),path=require('node:path');
const root=path.resolve(process.argv[2]);
const g=require(path.join(root,'dist/extraction/grammars'));
(async()=>{
  const langs=process.argv.slice(4);if(!langs.length)langs.push('nix','terraform');await g.initGrammars();await g.loadGrammarsForLanguages(langs);
  const out={};
  for(const name of langs){
    const l=g.getParser(name).language;
    out[name]={abi:l.abiVersion,states:l.stateCount,kinds:Array.from({length:l.nodeTypeCount},(_,i)=>l.nodeTypeForId(i)),
      fields:Array.from({length:l.fieldCount},(_,i)=>l.fieldNameForId(i+1))};
  }
  fs.writeFileSync(process.argv[3],JSON.stringify(out,null,2)+'\n');
})().catch(err=>{console.error(err);process.exitCode=1;});
