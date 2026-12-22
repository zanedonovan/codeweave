// Dev-only. Observe the original JS pass immediately before the Stage-A facts
// are consumed. Nothing from a C fixture is ever compiled or executed.
const fs=require('node:fs'),path=require('node:path'),cp=require('node:child_process'),crypto=require('node:crypto'),Module=require('node:module');
const up=path.resolve(process.argv[2]),out=path.resolve(process.argv[3]),pin='0be8aa41994daa80a3f2262bed4c6ff12dc4494b';
const hash=x=>crypto.createHash('sha256').update(x).digest('hex');
if(cp.execFileSync('git',['-C',up,'rev-parse','HEAD'],{encoding:'utf8'}).trim()!==pin)throw Error('wrong reference revision');
process.env.SPANNERCG_KERNEL='0';
const ts=require(path.join(up,'node_modules/typescript')),constant=require('./static-literal.cjs')(ts);
const origin='src/resolution/c-fnptr-synthesizer.ts',dist=path.join(up,'dist/resolution/c-fnptr-synthesizer.js'),compiled=fs.readFileSync(dist,'utf8');
if(hash(fs.readFileSync(path.join(up,origin)))!=='eb74db9a729b7b4629bffae02e0e5bf14ec3af738add8c664a918d008c212948')throw Error('unrecognized original source');
if(hash(compiled)!=='6f7d69464f245f6c94d4db111630dc3b415b2fca69c6d388687dfb169b8afd81')throw Error('original compiled artifact differs; run pinned npm ci + npm run build');
// Distinct from reimplementing regexes: every original loop has run. Intercept
// at the C/NAPI contract boundary before resolver-specific include filtering.
const anchor='const includes = scanIncludes(file);';
if(compiled.split(anchor).length!==2)throw Error('Stage A observation point changed');
const capture=`return {fnPtrTypedefs:[...fnPtrTypedefs],fnTypeTypedefs:[...fnTypeTypedefs],structs:fileNodes.filter(n=>n.kind==='struct').map(st=>({id:st.id,parsed:rawFieldsByNode.has(st.id),fields:(rawFieldsByNode.get(st.id)||[]).map(f=>[f.name??'',f.index,f.ptr,f.type])})),inlinePtr,inlineTypes:[...inlineTypes],inlineTags:[...inlineTags],initTokens:[...initTokens],arrayElems:[...arrayElems],aliasNames:[...aliasNames],dPairs:[...dPairs],dispatchFields:[...dispatchFields],arrayDispatchNames:[...arrayNames],includes:[...raw(file).matchAll(new RegExp(INCLUDE_RE))].map(m=>m[1])};`;
const mod=new Module(dist);mod.filename=dist;mod.paths=Module._nodeModulePaths(path.dirname(dist));mod._compile(compiled.replace(anchor,capture+'\n'+anchor),dist);
const {extractFromSource}=require(path.join(up,'dist/extraction')),grammar=require(path.join(up,'dist/extraction/grammars'));
async function main(){
 await grammar.initGrammars();await grammar.loadGrammarsForLanguages(['c','cpp']);
 const fixtures=[],seen=new Set();
 for(const name of ['c-fnptr-kernel-sweep.test.ts','c-fnptr-synthesizer.test.ts']){
   const origin='__tests__/'+name,sf=ts.createSourceFile(name,fs.readFileSync(path.join(up,origin),'utf8'),ts.ScriptTarget.Latest,true);
   const visit=n=>{
    if(ts.isCallExpression(n)&&n.expression.getText(sf)==='write'){const file=constant(n.arguments[0],new Map()),s=constant(n.arguments[1],new Map());
      if(typeof file==='string'&&typeof s==='string'&&/\.(?:[ch]|cpp|hpp|def|inc)$/.test(file)&&!seen.has(hash(s))){seen.add(hash(s));fixtures.push({origin,line:sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1,file,source:s,sha256:hash(s)});}
    }ts.forEachChild(n,visit);
   };visit(sf);
 }
 for(const x of fixtures){
   // Non-indexed .def/.inc content is still passive C input to the native scan
   // API; a synthetic .c logical name selects the source sweep, not resolution.
   const logical='sample.c',nodes=extractFromSource(logical,x.source,'c').nodes.filter(n=>n.kind==='struct');
   x.structs=nodes.map(n=>[n.id,n.startLine,n.endLine]);
   x.expected=await mod.exports.cFnPointerDispatchEdges({}, {getAllFiles:()=>[logical],readFile:()=>x.source,fileExists:()=>false,getNodesInFile:()=>nodes},async()=>{});
 }
 fs.writeFileSync(out,JSON.stringify({revision:pin,scope:'Original JavaScript Stage A, one isolated source per record. Ordered intermediate filter facts, not final dispatch edge counts. Non-indexed .def/.inc payloads passed as C data, include captures (not resolved paths).',fixtures})+'\n');
 console.log('verified original inputs:',fixtures.length);
}
main().catch(e=>{console.error(e);process.exitCode=1;});
