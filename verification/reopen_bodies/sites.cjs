const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const source=fs.readFileSync(0,'utf8'),file='db-reopen-on-replace.test.ts',program=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
const rows=[],conditions=new Map();
function read(n,groups){
 if(ts.isVariableDeclaration(n)&&ts.isIdentifier(n.name)&&n.initializer&&['posixOnly','windowsOnly'].includes(n.name.text)){
   conditions.set(n.name.text,n.initializer.getText(program));
 }
 if(ts.isCallExpression(n)){
  const name=n.expression.getText(program),label=n.arguments[0];
  if(name==='describe'&&ts.isStringLiteralLike(label)){read(n.arguments[1],[...groups,label.text]);return;}
  if(['it','posixOnly','windowsOnly'].includes(name)){
   if(!groups.length||!ts.isStringLiteralLike(label))throw Error('invalid declaration');
   let expects=0;function count(x){if(ts.isCallExpression(x)&&x.expression.getText(program)==='expect')expects++;ts.forEachChild(x,count);}
   count(n.arguments[1]);if(!expects)throw Error('missing assertion');
   rows.push({file,title:[...groups,label.text].join(' '),line:program.getLineAndCharacterOfPosition(n.getStart(program)).line+1,expect_sites:expects,gate:name});return;
  }
 }
 ts.forEachChild(n,x=>read(x,groups));
}
read(program,[]);
if(conditions.get('posixOnly')!=="it.runIf(process.platform !== 'win32')"||conditions.get('windowsOnly')!=="it.runIf(process.platform === 'win32')")throw Error('unexpected platform predicates');
process.stdout.write(JSON.stringify(rows));
