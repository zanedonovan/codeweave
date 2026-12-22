// Dev-only: parse human-authored language-boundary controls using the pinned
// independent reference. The snippets and their comments are data, never run.
const fs=require('node:fs'),path=require('node:path'),cp=require('node:child_process'),crypto=require('node:crypto');
const pin='0be8aa41994daa80a3f2262bed4c6ff12dc4494b', up=path.resolve(process.argv[2]),out=process.argv[3];
if(cp.execFileSync('git',['-C',up,'rev-parse','HEAD'],{encoding:'utf8'}).trim()!==pin)throw Error('wrong pin');
process.env.SPANNERCG_KERNEL='0';
const grammar=require(path.join(up,'dist/extraction/grammars'));const {extractFromSource}=require(path.join(up,'dist/extraction'));
const cases=JSON.parse(fs.readFileSync(path.join(__dirname,'guard-inputs.json')));
(async()=>{await grammar.initGrammars();await grammar.loadGrammarsForLanguages(['typescript','java','cpp']);
for(const c of cases){const g=extractFromSource(c.path,c.source,c.lang);if(g.errors?.length) throw Error(c.path+': '+g.errors);
c.sourceSha256=crypto.createHash('sha256').update(c.source).digest('hex');
c.nodes=g.nodes.map(n=>{const {id,kind,name,qualifiedName,filePath,language,startLine,endLine,startColumn,endColumn,signature,docstring,updatedAt,...attrs}=n;return [id,kind,name,qualifiedName,filePath,language,startLine,endLine,startColumn,endColumn,signature??null,docstring??null,attrs]});
c.edges=g.edges.map(e=>[e.source,e.target,e.kind,e.line??null,e.column??null,e.provenance??'tree-sitter',e.metadata??null]);c.refs=g.unresolvedReferences.map(r=>[r.fromNodeId,r.referenceName,r.referenceKind,r.line,r.column,r.candidates??[]]);}
fs.writeFileSync(out,JSON.stringify({upstream:pin,scope:'Authored source controls, not additional upstream Vitest bodies. Exact sorted multiset compared, source text preserved.',cases},null,2)+'\n')})().catch(err=>{console.error(err);process.exit(1)});
