// Treat original fixtures as literal data. No transpiled source is loaded or executed.
const fs=require('node:fs'),path=require('node:path');
const [up,op,root]=process.argv.slice(2);
const ts=require(path.join(up,'node_modules/typescript'));
function parse(src){const sf=ts.createSourceFile('original.ts',src,ts.ScriptTarget.Latest,true);if(sf.parseDiagnostics.length)throw Error('invalid original');return sf}
function literal(n){
 if(ts.isStringLiteralLike(n))return n.text;
 if(ts.isBinaryExpression(n)&&n.operatorToken.kind===ts.SyntaxKind.PlusToken)return literal(n.left)+literal(n.right);
 throw Error('not a literal concatenation');
}
if(op==='fixtures'){
 const r={ts:{},js:{},typed:{},stat:{},single:{},adaptive:{}};
 function walk(sf,n,body){
   if(ts.isCallExpression(n)){
     if(n.expression.getText(sf)==='it')body=sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
     if(n.expression.getText(sf)==='write'&&n.arguments.length===2&&ts.isStringLiteralLike(n.arguments[0])){
       r.adaptive['src/'+literal(n.arguments[0])]=literal(n.arguments[1]).trimStart();
     }
     if([2011,1681,2754].includes(body)&&n.expression.getText(sf)==='fs.writeFileSync'){
       const [p,v]=n.arguments; const filename=p.arguments.slice(1).map(literal).join('/');
       r[{2011:'typed',1681:'stat',2754:'single'}[body]][filename]=literal(v);
     }
   }
   if(ts.isObjectLiteralExpression(n)){
    const o=Object.fromEntries(n.properties.filter(x=>ts.isPropertyAssignment(x)&&ts.isStringLiteralLike(x.initializer)).map(x=>[x.name.getText(sf),x.initializer.text]));
    if(o.lang==='TypeScript (= new T)')r.ts[o.file]=o.src;
    if(o.lang==='JavaScript (= new T)')r.js[o.file]=o.src;
   }
   ts.forEachChild(n,c=>walk(sf,c,body))
 }
 for(const src of JSON.parse(fs.readFileSync(0,'utf8'))){const sf=parse(src);walk(sf,sf)}
 process.stdout.write(JSON.stringify(r));
}else{
 const names=JSON.parse(fs.readFileSync(0,'utf8')).map(f=>path.join(root,f));
 const program=ts.createProgram(names,{strict:true,allowJs:true,checkJs:true,noEmit:true,types:[],target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.CommonJS});
 const tc=program.getTypeChecker(),calls=[];
 for(const fn of names){
 const sf=program.getSourceFile(fn);
 function walk(n,owner){
  if(ts.isFunctionDeclaration(n))owner=n.name?.text;
  if(ts.isMethodDeclaration(n))owner=n.parent.name?.text+'::'+n.name.getText(sf);
  if(owner&&ts.isCallExpression(n)&&ts.isPropertyAccessExpression(n.expression)){
   const d=tc.getResolvedSignature(n)?.declaration;
   if(d && names.includes(d.getSourceFile().fileName)&&ts.isMethodDeclaration(d)){
    const p=sf.getLineAndCharacterOfPosition(n.expression.getStart(sf)),ds=d.getSourceFile(),loc=ds.getLineAndCharacterOfPosition(d.getStart(ds));
    calls.push({file:path.relative(root,fn),owner,at:[p.line+1,p.character],target_file:path.relative(root,ds.fileName),target:d.parent.name?.text+'::'+d.name.getText(ds),target_at:[loc.line+1,loc.character]});
   }
  }
  ts.forEachChild(n,c=>walk(c,owner));
 }
 walk(sf);
 }
 process.stdout.write(JSON.stringify({version:ts.version,calls,errors:ts.getPreEmitDiagnostics(program).map(d=>d.code)}));
}
