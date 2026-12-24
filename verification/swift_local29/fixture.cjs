const fs=require('node:fs'),path=require('node:path');
const up=path.resolve(process.argv[2]);
const ts=require(require.resolve('typescript',{paths:[up]}));
const root=ts.createSourceFile('resolution.test.ts',fs.readFileSync(0,'utf8'),ts.ScriptTarget.Latest,true);
if(root.parseDiagnostics.length)throw Error('invalid pinned source');
const line=n=>root.getLineAndCharacterOfPosition(n.getStart(root)).line+1;
let found;
function visit(n) {
  if(ts.isObjectLiteralExpression(n)) {
    const m=Object.fromEntries(n.properties.filter(x=>ts.isPropertyAssignment(x)&&ts.isStringLiteralLike(x.initializer)).map(x=>[x.name.getText(root),x.initializer.text]));
    if(m.lang==='Swift (let x = T())'){
      if(found || m.file!=='svc.swift' || line(n)!==1945 || !ts.isArrayLiteralExpression(n.parent) || n.parent.elements.indexOf(n)!==6)
        throw Error('moved or duplicate pinned case');
      found={source:m.src,file:m.file,origin:1945,parameter_index:6,declaration_line:1970,parameter_id:m.lang};
    }
  }
  ts.forEachChild(n,visit);
}
visit(root);
if(!found)throw Error('missing literal Swift source');
process.stdout.write(JSON.stringify(found));
