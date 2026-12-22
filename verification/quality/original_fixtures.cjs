/* Read literal fixture data from the pinned MIT reference's tests; never evaluate the test/fixture. */
const fs = require('node:fs'),path=require('node:path');
const root=path.resolve(process.argv[2]);
const ts=require(require.resolve('typescript',{paths:[root]}));
function literal(n) {
  if(ts.isStringLiteralLike(n))return n.text;
  if(ts.isNumericLiteral(n))return Number(n.text);
  if(n.kind===ts.SyntaxKind.TrueKeyword)return true;
  if(n.kind===ts.SyntaxKind.FalseKeyword)return false;
  if(ts.isObjectLiteralExpression(n)){
    const o=Object.create(null);
    for(const p of n.properties){
      if(!ts.isPropertyAssignment(p) || !(ts.isIdentifier(p.name)||ts.isStringLiteral(p.name)))throw 0;
      o[p.name.text]=literal(p.initializer);
    }
    return o;
  }
  if(ts.isArrayLiteralExpression(n))return n.elements.map(literal);
  throw 0;
}
function body(n,sf){
 if(ts.isStringLiteralLike(n))return n.text;
 if(ts.isCallExpression(n)&&n.expression.getText(sf)==='JSON.stringify'&&n.arguments.length===1)return JSON.stringify(literal(n.arguments[0]));
 throw 0;
}
function file(n,sf){
 if(ts.isStringLiteralLike(n))return n.text;
 if(ts.isCallExpression(n)&&n.expression.getText(sf)==='path.join'&&n.arguments.length>=2&&ts.isIdentifier(n.arguments[0])){
  return n.arguments.slice(1).map(x=>{if(!ts.isStringLiteralLike(x))throw 0;return x.text}).join('/');
 }
 throw 0;
}
const integration=process.argv[3]==='--framework-integration';
const allStatic=process.argv[3]==='--all-static';
const adjacent=process.argv[3]==='--native-and-app';
const additional=new Set(['gin-middleware-chain','react-native-bridge','expo-modules','fabric-view','rn-event-channel','react-hoc-component','drupal','vue-store-extraction'].map(x=>x+'.test.ts'));
function fixtureText(n,sf){
 if((integration||adjacent) && ts.isBinaryExpression(n)&&n.operatorToken.kind===ts.SyntaxKind.PlusToken)return fixtureText(n.left,sf)+fixtureText(n.right,sf);
 return body(n,sf);
}
const entries=[],dir=path.join(root,'__tests__');
for(const basename of fs.readdirSync(dir).filter(x=>integration ? x==='frameworks-integration.test.ts' : adjacent ? additional.has(x) : x.endsWith('-synthesizer.test.ts')||x==='goframe.test.ts').sort()){
 const sf=ts.createSourceFile(basename,fs.readFileSync(path.join(dir,basename),'utf8'),ts.ScriptTarget.Latest,true);
 let chosen=false;
 function visit(n){
  if(chosen&&!integration&&!allStatic&&!adjacent)return;
  if(ts.isCallExpression(n)&&n.expression.getText(sf)==='it'&&ts.isStringLiteralLike(n.arguments[0])){
   const fn=n.arguments[1];if(!fn?.body||!ts.isBlock(fn.body))return;
   const files=Object.create(null);let unsupported=false;
   const statements=[];
   function collect(b){for(const stmt of b.statements){
     if((integration||adjacent)&&ts.isTryStatement(stmt))collect(stmt.tryBlock);else statements.push(stmt);
   }}
   collect(fn.body);
   for(const stmt of statements){
    if(!ts.isExpressionStatement(stmt)||!ts.isCallExpression(stmt.expression))continue;
    const c=stmt.expression,callee=c.expression.getText(sf);
    if(!['write','fs.writeFileSync'].includes(callee))continue;
    try{
      const k=file(c.arguments[0],sf),s=fixtureText(c.arguments[1],sf);
      if(k in files||k.startsWith('/')||k.includes('\\')||k.includes('\0')||k.split('/').some(x=>['','.','..','.git'].includes(x)))throw 0;
      files[k]=s;
    } catch {unsupported=true;break}
   }
   if(!unsupported&&Object.keys(files).length){entries.push({suite:basename,test:n.arguments[0].text,files});chosen=true;}
   return;
  }
  ts.forEachChild(n,visit);
 }
 visit(sf);
}
process.stdout.write(JSON.stringify(entries));
