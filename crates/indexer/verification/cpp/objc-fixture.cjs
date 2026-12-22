// Extract the three verbatim Objective-C strings from this original test's TS
// AST. Never load the test as code or execute a command constructed from it.
const fs=require('node:fs'),path=require('node:path');
const root=path.resolve(process.argv[2]),ts=require(require.resolve('typescript',{paths:[root]}));
const sf=ts.createSourceFile('extraction.test.ts',fs.readFileSync(path.join(root,'__tests__/extraction.test.ts'),'utf8'),ts.ScriptTarget.Latest,true);
const title='resolves single-arg selectors, class-message receivers, and #import headers';
const files={};let found=0;
function visit(n){
  if(ts.isCallExpression(n)&&n.expression.getText(sf)==='it'&&n.arguments[0]?.text===title){
    ++found;
    for(const stmt of n.arguments[1].body.statements){
      if(!ts.isExpressionStatement(stmt)||!ts.isCallExpression(stmt.expression))continue;
      const call=stmt.expression;
      if(call.expression.getText(sf)!=='fs.writeFileSync')continue;
      const [dest,src]=call.arguments;
      if(!ts.isCallExpression(dest)||dest.expression.getText(sf)!=='path.join'||dest.arguments.length!==2||dest.arguments[0].getText(sf)!=='tempDir'||!ts.isStringLiteral(dest.arguments[1])||!ts.isStringLiteralLike(src))throw Error('nonliteral original fixture');
      const name=dest.arguments[1].text;
      if(!['SDImageCache.h','SDImageCache.m','SDManager.m'].includes(name)||name in files)throw Error('unexpected fixture path');
      files[name]=src.text;
    }
  } else ts.forEachChild(n,visit);
}
visit(sf);if(found!==1||Object.keys(files).length!==3)throw Error('changed fixture');
process.stdout.write(JSON.stringify({test:title,files}));
