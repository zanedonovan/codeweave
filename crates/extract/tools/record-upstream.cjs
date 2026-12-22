// Dev-only oracle, not used at build or runtime. Pass the built pinned upstream checkout.
const fs=require('node:fs'),path=require('node:path');
const root=path.resolve(process.argv[2]),dir=process.argv[4] ? path.resolve(process.argv[4]) : path.join(__dirname,'..','tests','fixtures');
const {initGrammars,loadGrammarsForLanguages,detectLanguage}=require(path.join(root,'dist/extraction/grammars'));
const {extractFromSource}=require(path.join(root,'dist/extraction'));
process.env.SPANNERCG_KERNEL='0';
function fields(g){
  return {
    nodes:g.nodes.map(n=>{
      const {id,kind,name,qualifiedName,filePath,language,startLine,endLine,startColumn,endColumn,signature,docstring,updatedAt,...attrs}=n;
      return [id,kind,name,qualifiedName,filePath,language,startLine,endLine,startColumn,endColumn,signature??null,docstring??null,attrs]}),
    edges:g.edges.map(e=>[e.source,e.target,e.kind,e.line??null,e.column??null,e.provenance??'tree-sitter',e.metadata??null]),
    refs:g.unresolvedReferences.map(r=>[r.fromNodeId,r.referenceName,r.referenceKind,r.line,r.column,r.candidates??[]]),
  };
}
async function main(){
  await initGrammars();
  const names=fs.readdirSync(dir).sort(),langs=[...new Set(names.map(n=>detectLanguage(n)))];
  await loadGrammarsForLanguages(langs);
  const out=[];
  for(const name of names) {
    const source=fs.readFileSync(path.join(dir,name),'utf8'),file='fixtures/'+name,lang=detectLanguage(name,source);
    const ret=extractFromSource(file,source,lang);
    if(ret.errors?.length) throw Error(name+': '+JSON.stringify(ret.errors));
    out.push({name,lang,...fields(ret)});
  }
  const target=path.resolve(process.argv[3]);fs.mkdirSync(target,{recursive:true});
  for(const entry of out)fs.writeFileSync(path.join(target,entry.name+'.json'),JSON.stringify(entry)+'\n');
}
main().catch(e=>{console.error(e);process.exitCode=1;});
