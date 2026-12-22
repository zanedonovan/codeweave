// The compiler type-checks only the six named fixture files and its built-in libs.
// No tsconfig, project plugins, package scripts, emitting or execution.
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const root=path.resolve(process.argv[3]),paths=[];
for(const app of ['admin','billing']) for(const role of ['controller','repository','service'])
 paths.push(path.join(root,'apps',app,'src/users','user.'+role+'.ts'));
const opt={noEmit:true,strict:true,types:[],module:ts.ModuleKind.Node16,moduleResolution:ts.ModuleResolutionKind.Node16,target:ts.ScriptTarget.ES2022,skipLibCheck:true};
const program=ts.createProgram(paths,opt), checker=program.getTypeChecker();
const ds=ts.getPreEmitDiagnostics(program).map(d=>({code:d.code,file:d.file?path.relative(root,d.file.fileName):null,line:d.file&&d.start!==undefined?d.file.getLineAndCharacterOfPosition(d.start).line+1:null}));
const calls=[];
for(const abs of paths){
 const f=program.getSourceFile(abs);
 function walk(n,owner){
  if(ts.isMethodDeclaration(n))owner=n.name.getText(f);
  if(ts.isCallExpression(n)&&ts.isPropertyAccessExpression(n.expression)&&ts.isPropertyAccessExpression(n.expression.expression)&&n.expression.expression.expression.kind===ts.SyntaxKind.ThisKeyword){
   const sign=checker.getResolvedSignature(n),decl=sign?.getDeclaration(),p=f.getLineAndCharacterOfPosition(n.expression.name.getStart(f));
   calls.push({file:path.relative(root,abs),owner,callee:n.expression.name.text,line:p.line+1,column:p.character,
    target_file:decl?.name?path.relative(root,decl.getSourceFile().fileName):null,target:decl?.name?.getText()??null});
  }
  ts.forEachChild(n,c=>walk(c,owner));
 }
 walk(f,null);
}
console.log(JSON.stringify({compiler:ts.version,diagnostics:ds,calls}));
