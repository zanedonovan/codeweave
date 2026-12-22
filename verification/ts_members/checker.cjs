// Ask the actual pinned TS checker about declared signatures. Do not execute user TS.
const [lib, root] = process.argv.slice(2);
const ts=require(lib), path=require('node:path');
const sources=['api.ts','other.ts','use.ts'].map(p=>path.join(root,p));
const program=ts.createProgram(sources,{strict:true,noEmit:true,target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.CommonJS,types:[]});
const checker=program.getTypeChecker();
const source=program.getSourceFile(sources[2]);
const errors=ts.getPreEmitDiagnostics(program).map(d=>({code:d.code,file:d.file&&path.basename(d.file.fileName),line:d.file&&d.start!==undefined?1+d.file.getLineAndCharacterOfPosition(d.start).line:null}));
const calls=[];
for(const fn of source.statements){
  if(!ts.isFunctionDeclaration(fn)||!fn.name)continue;
  function walk(n){if(ts.isCallExpression(n)&&ts.isPropertyAccessExpression(n.expression)){
    const pos=source.getLineAndCharacterOfPosition(n.expression.name.getStart(source));
    const decl=checker.getResolvedSignature(n)?.declaration;
    if(decl){
      const def=decl.getSourceFile(),loc=def.getLineAndCharacterOfPosition(decl.getStart(def));
      calls.push({caller:fn.name.text,at:[pos.line+1,pos.character],target_file:path.basename(def.fileName),target_line:loc.line+1,signature:ts.SyntaxKind[decl.kind]});
    }
  } ts.forEachChild(n,walk);}
  if(fn.body)walk(fn.body);
}
process.stdout.write(JSON.stringify({version:ts.version,errors,calls}));
