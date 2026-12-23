const fs = require('node:fs'), path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const sf=ts.createSourceFile('resolution.test.ts',fs.readFileSync(0,'utf8'),ts.ScriptTarget.Latest,true);
const files={};
function visit(n) {
  if(ts.isCallExpression(n)&&n.expression.getText(sf)==='it'&&sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1===3171){
    const read=w=>{if(ts.isCallExpression(w)&&w.expression.getText(sf)==='fs.writeFileSync'){
      const [dest,src]=w.arguments;
      if(!ts.isCallExpression(dest)||dest.expression.getText(sf)!=='path.join'||dest.arguments[0].getText(sf)!=='tempProject'||!ts.isStringLiteralLike(src))throw Error('unsupported fixture');
      const rel=dest.arguments.slice(1).map(s=>{if(!ts.isStringLiteralLike(s))throw Error('unsupported path');return s.text}).join('/');
      if(!['src/main.cpp','include/utils.h'].includes(rel)||files[rel])throw Error('duplicate/unknown path');
      files[rel]=src.text;
    }ts.forEachChild(w,read)};read(n);return;
  }ts.forEachChild(n,visit);
}visit(sf);if(Object.keys(files).length!==2)throw Error('wrong fixture');process.stdout.write(JSON.stringify(files));
