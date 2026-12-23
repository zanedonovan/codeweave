// Literal input projector for eight pinned tests. No source or test body is evaluated.
const path=require('node:path').posix,up=process.argv[2],ts=require(require.resolve('typescript',{paths:[up]}));
const cases=new Set(process.argv.slice(3).map(Number)),root=ts.createSourceFile('input.ts',require('fs').readFileSync(0,'utf8'),ts.ScriptTarget.Latest,true),out={};
if(root.parseDiagnostics.length)throw Error('unparseable test source');
function value(n,env){
 if(ts.isStringLiteralLike(n))return n.text;
 if(ts.isIdentifier(n)&&env.has(n.text))return env.get(n.text);
 if(ts.isBinaryExpression(n)&&n.operatorToken.kind===ts.SyntaxKind.PlusToken)return value(n.left,env)+value(n.right,env);
 if(ts.isCallExpression(n)&&n.expression.getText(root)==='path.join')return path.join(...n.arguments.map(x=>value(x,env)));
 throw Error('unsupported path/source expression: '+n.getText(root));
}
function visit(n,site,env){
 if(ts.isCallExpression(n)&&n.expression.getText(root)==='it'){site=1+root.getLineAndCharacterOfPosition(n.getStart(root)).line;env=new Map([['tempDir',''],['tmpDir','']]);}
 if(cases.has(site)){
  if(ts.isVariableDeclaration(n)&&ts.isIdentifier(n.name)&&n.initializer&&ts.isCallExpression(n.initializer)&&n.initializer.expression.getText(root)==='path.join')env.set(n.name.text,value(n.initializer,env));
  if(ts.isForOfStatement(n)&&n.statement.getText(root).includes('fs.writeFileSync')){
   if(!ts.isVariableDeclarationList(n.initializer)||!ts.isArrayLiteralExpression(n.expression))throw Error('not literal loop');
   const i=n.initializer.declarations[0].name.getText(root);for(const v of n.expression.elements){const sub=new Map(env);sub.set(i,value(v,env));visit(n.statement,site,sub);}return;
  }
  if(ts.isCallExpression(n)&&n.expression.getText(root)==='fs.writeFileSync'){
    const [where,s]=n.arguments,p=value(where,env);if(!p||path.isAbsolute(p)||p.split('/').includes('..'))throw Error('unconfined');
    if(Object.hasOwn(out[site]??={},p))throw Error('duplicate fixture');out[site][p]=value(s,env);return;
  }
 }
 ts.forEachChild(n,c=>visit(c,site,env));
} visit(root,0,new Map());if(Object.keys(out).length!==cases.size)throw Error('incomplete');
console.log(JSON.stringify(out));
