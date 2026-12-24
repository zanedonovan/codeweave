// Read the five original literal writes from the pinned test; never evaluate it.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const ts = require(require.resolve('typescript', {paths: [path.resolve(process.argv[2])]}));
const sf = ts.createSourceFile('frameworks-integration.test.ts', fs.readFileSync(0,'utf8'), ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length) throw Error('unparseable upstream source');
let matched=0;
const files={};
function literal(n) {
  if(ts.isStringLiteral(n)) return n.text;
  if(ts.isBinaryExpression(n)&&n.operatorToken.kind===ts.SyntaxKind.PlusToken) return literal(n.left)+literal(n.right);
  throw Error('nonliteral original fixture');
}
function read(n) {
  if(ts.isCallExpression(n)&&n.expression.getText(sf)==='fs.writeFileSync') {
    const [target,body]=n.arguments;
    if(n.arguments.length!==2||!ts.isCallExpression(target)||target.expression.getText(sf)!=='path.join'||target.arguments.length!==2) throw Error('unsupported path');
    const root=target.arguments[0].getText(sf), tail=literal(target.arguments[1]);
    const prefix=root==='javaDir'?'src/main/java/com/example/user/':root==='tmpDir'?'':null;
    if(prefix===null||tail.startsWith('/')||tail.includes('..')||tail.includes('\\'))throw Error('unbound path');
    const key=prefix+tail;
    if(Object.hasOwn(files,key))throw Error('duplicate fixture path');
    files[key]=literal(body);
  }
  ts.forEachChild(n,read);
}
function visit(n) {
  if(ts.isCallExpression(n)&&n.expression.getText(sf)==='it'&&sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1===327) {
    if(n.arguments.length!==2||literal(n.arguments[0])!=='connects controller -> @Resource bean -> interface -> impl end-to-end'||!ts.isArrowFunction(n.arguments[1]))throw Error('unexpected original case');
    matched++;read(n.arguments[1]);
  }
  ts.forEachChild(n,visit);
}
visit(sf);
if(matched!==1||Object.keys(files).length!==5||Object.keys(files).filter(p=>p.endsWith('.java')).length!==4)throw Error('wrong fixture census');
process.stdout.write(JSON.stringify(files));
