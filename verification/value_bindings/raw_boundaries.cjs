// Read only two pinned literal fixture declarations; no fixture/source evaluation.
const fs=require('node:fs'),path=require('node:path');
const root=path.resolve(process.argv[2]),ts=require(require.resolve('typescript',{paths:[root]}));
const sf=ts.createSourceFile('function-ref.test.ts',fs.readFileSync(path.join(root,'__tests__','function-ref.test.ts'),'utf8'),ts.ScriptTarget.Latest,true);
const out={};
function visit(n) {
  if(ts.isCallExpression(n)&&n.expression.getText(sf)==='it'&&ts.isStringLiteral(n.arguments[0])&&/^(C UNGATED TABLES:|PHP: HOF string)/.test(n.arguments[0].text)){
     const project={};for(const s of n.arguments[1].body.statements){
        if(!ts.isExpressionStatement(s)||!ts.isCallExpression(s.expression)||s.expression.expression.getText(sf)!=='fs.writeFileSync')continue;
        const [p,v]=s.expression.arguments;
        if(!ts.isCallExpression(p)||p.expression.getText(sf)!=='path.join'||p.arguments.length!==2||p.arguments[0].getText(sf)!=='tmpDir'||!ts.isStringLiteralLike(p.arguments[1]))throw Error('unexpected fixture path');
        const k=p.arguments[1].text;if(!/^[A-Za-z0-9_]+\.(?:c|php)$/.test(k)||k in project)throw Error('out of scope');
        if(ts.isStringLiteralLike(v))project[k]=v.text;
        else if(ts.isCallExpression(v)&&ts.isPropertyAccessExpression(v.expression)&&v.expression.name.text==='join'&&ts.isArrayLiteralExpression(v.expression.expression)&&v.arguments.length===1&&ts.isStringLiteralLike(v.arguments[0])&&v.arguments[0].text==='\n'&&v.expression.expression.elements.every(ts.isStringLiteralLike))project[k]=v.expression.expression.elements.map(e=>e.text).join('\n');
        else throw Error('unrecognized source initializer');
     }out[n.arguments[0].text.startsWith('PHP:')?'php':'c']=project;
     return;
  }
  ts.forEachChild(n,visit);
}
visit(sf);if(Object.keys(out.c).length!==5||Object.keys(out.php).length!==2)throw Error('fixture count drift');process.stdout.write(JSON.stringify(out));
