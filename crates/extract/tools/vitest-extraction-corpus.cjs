// Dev-only. Hydrate only static source literals in the MIT reference's tests;
// execute the pinned parser, never the input program or its Vitest suite.
const fs = require('node:fs'), path = require('node:path'), cp = require('node:child_process'), crypto = require('node:crypto');
const pin='0be8aa41994daa80a3f2262bed4c6ff12dc4494b', up=path.resolve(process.argv[2]), out=path.resolve(process.argv[3]);
if(cp.execFileSync('git',['-C',up,'rev-parse','HEAD'],{encoding:'utf8'}).trim()!==pin)throw Error('wrong reference revision');
const ts=require(path.join(up,'node_modules/typescript'));
process.env.SPANNERCG_KERNEL='0';
const grammar=require(path.join(up,'dist/extraction/grammars'));
const {extractFromSource}=require(path.join(up,'dist/extraction'));
const langs=new Set('c cpp csharp java typescript tsx javascript jsx swift kotlin php go scala dart rust ruby r luau lua python'.split(' '));
const hash=s=>crypto.createHash('sha256').update(s).digest('hex');
const constant = require('./static-literal.cjs')(ts);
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
  await grammar.initGrammars();await grammar.loadGrammarsForLanguages([...langs]);const cases=[],skips={},seen=new Set();
  const skip=reason=>{skips[reason]=(skips[reason]??0)+1;};
  for(const name of fs.readdirSync(path.join(up,'__tests__')).filter(n=>n.endsWith('.test.ts')).sort()){
    const origin='__tests__/'+name,source=fs.readFileSync(path.join(up,origin),'utf8');
    if(!source.includes('extractFromSource('))continue;
    const sf=ts.createSourceFile(name,source,ts.ScriptTarget.Latest,true);
    function walk(n,env,suite){
      if(ts.isBlock(n)||ts.isSourceFile(n)){const scope=new Map(env);for(const stmt of n.statements)walk(stmt,scope,suite);return;}
      if(ts.isFunctionLike(n)){
        env=new Map(env);
        for(const param of n.parameters)if(ts.isIdentifier(param.name))env.set(param.name.text,undefined);
      }
      if(ts.isVariableDeclaration(n)&&ts.isIdentifier(n.name)){
        const immutable=ts.isVariableDeclarationList(n.parent)&&(n.parent.flags&ts.NodeFlags.Const)!==0;
        env.set(n.name.text,immutable?constant(n.initializer,env):undefined);
      }
      if(ts.isCallExpression(n)){
        const callee=n.expression.getText(sf);
        if(['it','test'].includes(callee)&&ts.isStringLiteralLike(n.arguments[0]))suite=n.arguments[0].text;
        if(callee==='extractFromSource'){
          const file=constant(n.arguments[0],env),body=constant(n.arguments[1],env);
          if(typeof body!=='string'||typeof file!=='string'){skip('dynamic source or path');return;}
          if(n.arguments[2]&&typeof constant(n.arguments[2],env)!=='string'){skip('dynamic language');return;}
          const lang=constant(n.arguments[2],env)??grammar.detectLanguage(file,body);
          if(!langs.has(lang)){skip('outside original 20-mode kernel');return;}
          const sha=hash(body),key=JSON.stringify([file,lang,sha]);if(seen.has(key)){skip('identical file,language,source');return;} seen.add(key);
          const line=sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
          const g=extractFromSource(file,body,lang);
          cases.push({id:name+':'+line,origin,test:suite,line,path:file,lang,sha256:sha,source:body,errors:g.errors??[],...fields(g)});
          return;
        }
      }
      ts.forEachChild(n,c=>walk(c,env,suite));
    }
    walk(sf,new Map(),null);
  }
  fs.mkdirSync(out,{recursive:true});if(fs.readdirSync(out).length)throw Error('output must be an empty directory');
  let shard='',count=0;const emit=()=>{fs.writeFileSync(path.join(out,'cases-'+String(count++).padStart(3,'0')+'.jsonl'),shard);shard='';};
  for(const row of cases){const line=JSON.stringify(row)+'\n';if(shard&&Buffer.byteLength(shard+line)>65536)emit();shard+=line;}if(shard)emit();
  const stats={revision:pin,sourceSuiteLicense:'MIT',scope:'Statically resolvable direct extractFromSource(path, source[,language]) calls in top-level __tests__/*.test.ts, filtered to original 20 native language modes. Skips dynamic expressions, deduplicates identical path/language/source. Sorted multiset of records includes duplicates; ignores runtime timestamp. Not general language or framework parity.',skips,cases:cases.length,langs:{},nodes:0,edges:0,refs:0};
  for(const c of cases){stats.langs[c.lang]=(stats.langs[c.lang]??0)+1;for(const k of ['nodes','edges','refs'])stats[k]+=c[k].length;}fs.writeFileSync(path.join(out,'manifest.json'),JSON.stringify(stats,null,2)+'\n');console.log(stats);
}
main().catch(e=>{console.error(e);process.exitCode=1;});
