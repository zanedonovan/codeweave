// Declared top-level callbacks in the pinned two suites, including one real SQLite availability guard.
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const result=[];
for(const [file,source] of Object.entries(JSON.parse(fs.readFileSync(0,'utf8')))){
 const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
 function visit(n,parents){
  if(ts.isCallExpression(n)){
   const fn=n.expression.getText(sf),arg=n.arguments[0];
   if(fn==='describe' || fn==='describe.skipIf(!HAS_SQLITE)'){
    if(!arg || !ts.isStringLiteralLike(arg))throw Error('unknown group');
    visit(n.arguments[1],[...parents,arg.text]);return;
   }
   if(fn==='it'){
    if(!arg || !ts.isStringLiteralLike(arg)||!parents.length)throw Error('unknown test');
    let sites=0;
    function count(x){if(ts.isCallExpression(x) && ts.isIdentifier(x.expression)&&x.expression.text==='expect')sites++; ts.forEachChild(x,count);}
    count(n.arguments[1]);if(!sites)throw Error('zero asserts');
    result.push({file,title:[...parents,arg.text].join(' '),line:sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1,expect_sites:sites});return;
   }
  }
  ts.forEachChild(n,c=>visit(c,parents));
 }
 visit(sf,[]);
}
process.stdout.write(JSON.stringify(result));
