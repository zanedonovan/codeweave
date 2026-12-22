// MIT. Use a built checkout of the pinned SpannerCG, with its locked dependencies.
const fs=require('node:fs'),path=require('node:path');
const [build, fixtureRoot, output]=process.argv.slice(2);
if(!build||!fixtureRoot||!output)throw Error('node upstream.cjs <upstream/dist> <fixtures> <out.json>');
const load=name=>require(path.resolve(build,name));
const grammars=load('extraction/grammars'),extractor=load('extraction/tree-sitter');
function inventory(dir){
 return fs.readdirSync(dir,{withFileTypes:true}).flatMap(e=>e.isDirectory()?inventory(path.join(dir,e.name)):[path.join(dir,e.name)]);
}
(async()=>{
 await grammars.initGrammars();await grammars.loadGrammarsForLanguages(['typescript','javascript','csharp','cfml']);
 const cases={};
 for(const file of inventory(fixtureRoot).sort()){
  const key=path.relative(fixtureRoot,file).split(path.sep).join('/'),source=fs.readFileSync(file,'utf8');
  const lang=grammars.detectLanguage(key,source);
  const frameworks=key==='conf/routes'?['play']:key.endsWith('.routing.yml')?['drupal']:key.startsWith('application')?['spring']:undefined;
  const r=extractor.extractFromSource(key,source,lang,frameworks);
  const ids=new Map(r.nodes.map(n=>[n.id,n.kind==='file'?'file':n.name]));
  cases[key]={language:lang,
   nodes:r.nodes.filter(n=>n.kind!=='file').map(n=>[n.kind,n.name,n.qualifiedName,n.startLine,n.endLine]).sort(),
   references:r.unresolvedReferences.map(x=>[ids.get(x.fromNodeId)||'?',x.referenceName,x.referenceKind,x.line]).sort(),
   contains:r.edges.filter(x=>x.kind==='contains').map(x=>[ids.get(x.source),ids.get(x.target)]).filter(x=>x.every(Boolean)).sort(),
   errors:r.errors.map(e=>e.severity)};
 }
 fs.writeFileSync(output,JSON.stringify(cases,null,2)+'\n');
})().catch(err=>{console.error(err);process.exit(1)});
