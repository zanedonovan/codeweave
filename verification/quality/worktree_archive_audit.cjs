// Pinned local Git/worktree test source and its lexical hooks/helpers, not execution.
'use strict';
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const want=[74,81,86,92,96,102,108,157,167,173,181,254,334,343,349,358];
if(file!=='worktree-detection.test.ts'||JSON.stringify(lines)!==JSON.stringify(want))throw Error('wrong worktree selection');
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('unparseable worktree source');
const opts={noLib:true,noResolve:true};
const host=ts.createCompilerHost(opts);host.getSourceFile=f=>f===file?sf:undefined;host.fileExists=f=>f===file;host.readFile=f=>f===file?source:undefined;
const checker=ts.createProgram([file],opts,host).getTypeChecker();
const inventory=[['vitest',['describe','it','expect','beforeEach','afterEach']],['child_process',['execFileSync']],['fs',['* as fs']],['os',['* as os']],['path',['* as path']],
 ['../src/sync/worktree',['detectWorktreeIndexMismatch','worktreeMismatchWarning','gitWorktreeRoot','gitCommonDir']],['../src/index',['default CodeGraph']],['../src/mcp/tools',['ToolHandler']]];
const actual=sf.statements.filter(ts.isImportDeclaration).map(d=>{
 const c=d.importClause,b=c?.namedBindings;
 if(!ts.isStringLiteral(d.moduleSpecifier)||!c||c.isTypeOnly)throw Error('unsupported worktree import');
 if(c.name){if(b)throw Error('mixed worktree import');return [d.moduleSpecifier.text,['default '+c.name.text]]}
 if(!b)throw Error('missing worktree import');
 const names=ts.isNamespaceImport(b)?['* as '+b.name.text]:[...b.elements].map(e=>{
  if(e.propertyName||e.isTypeOnly)throw Error('aliased worktree import');return e.name.text;
 });
 return [d.moduleSpecifier.text,names];
});
if(JSON.stringify(actual)!==JSON.stringify(inventory))throw Error('changed worktree imports');
const allowed=new Map([['expect','vitest'],['execFileSync','child_process'],['fs','fs'],['os','os'],['path','path'],
 ['detectWorktreeIndexMismatch','../src/sync/worktree'],['worktreeMismatchWarning','../src/sync/worktree'],
 ['gitWorktreeRoot','../src/sync/worktree'],['gitCommonDir','../src/sync/worktree'],['CodeGraph','../src/index'],['ToolHandler','../src/mcp/tools']]);
const line=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
const inside=(d,b)=>d.getStart(sf)>=b.getStart(sf)&&d.end<=b.end;
const helperNames=new Set(['36:git','41:real','309:addSubmodule','319:addBareGitlink']);
const outerNames=new Set(['46:mainRepo','47:worktree','48:nonGit','124:mainRepo','125:worktree','126:cg','127:handler',
 '217:mainRepo','218:worktree','219:mainCg','220:worktreeCg','221:handler','284:parent','285:subSource']);
const namespaceMethods={fs:new Set(['mkdtempSync','mkdirSync','writeFileSync','rmSync','realpathSync']),path:new Set(['join','resolve']),os:new Set(['tmpdir']),CodeGraph:new Set(['initSync'])};
const direct=new Set(['git','real','addSubmodule','addBareGitlink','detectWorktreeIndexMismatch','worktreeMismatchWarning','gitWorktreeRoot','gitCommonDir','execFileSync']);
const matcherMethods=new Set(['toBe','toBeNull','toContain','toBeFalsy']);
const graphMethods=new Set(['indexAll','destroy']);
const handlerMethods=new Set(['setDefaultProjectHint','setDefaultCodeGraph','execute']);
function expectCall(n){if(ts.isPropertyAccessExpression(n)&&n.name.text==='not')n=n.expression;return ts.isCallExpression(n)&&ts.isIdentifier(n.expression)&&n.expression.text==='expect'}
const found=new Set(),rows=[];
function site(n){
 const l=line(n),body=n.arguments[1];
 if(found.has(l)||!ts.isStringLiteralLike(n.arguments[0])||!body||(!ts.isArrowFunction(body)&&!ts.isFunctionExpression(body)))throw Error('wrong worktree body');
 found.add(l);const hooks=[];
 for(let p=n.parent;p;p=p.parent){
  if(!ts.isBlock(p)||!ts.isCallExpression(p.parent?.parent)||p.parent.parent.expression.getText(sf)!=='describe')continue;
  for(const statement of p.statements){
   if(!ts.isExpressionStatement(statement)||!ts.isCallExpression(statement.expression))continue;
   const call=statement.expression,name=call.expression.getText(sf);
   if(!['beforeEach','afterEach'].includes(name))continue;
   if(call.arguments.length!==1||!ts.isArrowFunction(call.arguments[0]))throw Error('unsupported worktree hook');
   hooks.push(call.arguments[0]);
  }
 }
 const expectedHooks=l<157?[50,68]:l<254?[129,151]:l===254?[223,247]:[287,304];
 if(JSON.stringify(hooks.map(line).sort((a,b)=>a-b))!==JSON.stringify(expectedHooks))throw Error('wrong worktree hook closure '+l);
 const roots=[body,...hooks],seen=new Set(),imports=new Set(),outer=new Set(),helpers=new Set(),methods=new Set(),pathAccess=new Set();
 let assertions=0;
 function audit(x){
  if(seen.has(x))return;seen.add(x);
  if(ts.isTypeNode(x))return;
  if(ts.isForOfStatement(x)){
   if(line(x)!==290||inside(x,body)||x.initializer.getText(sf)!=='const r'||x.expression.getText(sf)!=='[parent, subSource]')throw Error('foreign worktree loop');
  }else if(ts.isForStatement(x)||ts.isForInStatement(x)||ts.isWhileStatement(x)||ts.isDoStatement(x))throw Error('unreviewed worktree loop');
  if(ts.isPropertyAccessExpression(x)&&x.getText(sf)==='process.env.PATH'){
   if(l!==181||![189,190,195].includes(line(x))||!inside(x,body))throw Error('foreign environment access');
   pathAccess.add(line(x));
  }
  if(ts.isElementAccessExpression(x)&&!['res.content[0]','first.content[0]','second.content[0]','before.content[0]','after.content[0]'].includes(x.getText(sf)))throw Error('foreign worktree element access');
  if(ts.isNewExpression(x)){
   if(x.expression.getText(sf)!=='ToolHandler'||inside(x,body)||!['cg','mainCg'].includes(x.arguments[0]?.getText(sf)))throw Error('unreviewed worktree constructor');
   methods.add('new ToolHandler');
  }
  if(ts.isCallExpression(x)){
   const e=x.expression;
   if(ts.isIdentifier(e)){
    if(e.text==='expect'){if(!inside(x,body))throw Error('worktree assertion outside body');assertions++}
    else if(direct.has(e.text)){
     if(e.text==='execFileSync'&&(![37,310].includes(line(x))||!ts.isStringLiteral(x.arguments[0])||x.arguments[0].text!=='git'))throw Error('foreign process launch');
     methods.add('direct.'+e.text);
    }else throw Error('unbridged worktree invocation '+l+':'+e.text);
   }else if(ts.isPropertyAccessExpression(e)){
    const owner=e.expression.getText(sf),name=e.name.text;
    if(Object.hasOwn(namespaceMethods,owner)){
     if(!namespaceMethods[owner].has(name))throw Error('unbridged worktree namespace '+owner+'.'+name);
     methods.add(owner+'.'+name);
    }else if(['cg','mainCg','worktreeCg','handler'].includes(owner)){
     const ds=checker.getSymbolAtLocation(e.expression)?.declarations;
     if(!ds||ds.length!==1||!ts.isVariableDeclaration(ds[0])||!outerNames.has(line(ds[0])+':'+owner)||
       !(owner==='handler'?handlerMethods:graphMethods).has(name))throw Error('unbridged/shadowed worktree method');
     methods.add(owner+'.'+name);
    }else if(expectCall(e.expression)){
     if(!matcherMethods.has(name))throw Error('unreviewed worktree matcher '+name);methods.add('expect.'+name);
    }else throw Error('unbridged worktree call '+l+':'+owner+'.'+name);
   }else throw Error('dynamic worktree invocation');
  }
  if(ts.isIdentifier(x)){
   if(ts.isPropertyAccessExpression(x.parent)&&x.parent.name===x)return;
   if(ts.isPropertyAssignment(x.parent)&&x.parent.name===x&&!ts.isComputedPropertyName(x.parent.name))return;
   const sym=checker.getSymbolAtLocation(x);
   if(!sym){
    if(x.text!=='process'||x.parent?.parent?.getText(sf)!=='process.env.PATH'||l!==181)throw Error('unresolved worktree identifier '+x.text);
   }else for(const d of sym.declarations??[]){
    if(ts.isImportSpecifier(d)||ts.isNamespaceImport(d)||ts.isImportClause(d)){
     let imp=d;while(imp&&!ts.isImportDeclaration(imp))imp=imp.parent;
     if(!imp||allowed.get(x.text)!==imp.moduleSpecifier.text)throw Error('unbridged worktree import '+x.text);
     imports.add(x.text);
    }else if(d.getSourceFile()===sf&&!roots.some(b=>inside(d,b))){
     const key=line(d)+':'+d.name?.getText(sf);
     if(helperNames.has(key)&&ts.isFunctionDeclaration(d)){helpers.add(key);roots.push(d);audit(d)}
     else{
      if(!ts.isVariableDeclaration(d)||d.initializer||!outerNames.has(key))throw Error('unreviewed worktree outer binding '+key);
      outer.add(key);
     }
    }
   }
  }
  ts.forEachChild(x,audit);
 }
 for(const r of roots)audit(r);
 if(assertions<1||!imports.has('expect')||JSON.stringify([...pathAccess].sort((a,b)=>a-b))!==JSON.stringify(l===181?[189,190,195]:[]))
  throw Error('wrong worktree assertion/environment closure '+l);
 rows.push({line:l,expect_sites:assertions,imports:[...imports].sort(),helpers:[...helpers].sort(),
  outer:[...outer].sort(),hooks:expectedHooks,methods:[...methods].sort(),path_access:[...pathAccess].sort((a,b)=>a-b)});
}
function visit(n){if(ts.isCallExpression(n)&&want.includes(line(n))&&n.expression.getText(sf)==='it')site(n);ts.forEachChild(n,visit)}
visit(sf);
if(found.size!==want.length||rows.reduce((n,r)=>n+r.expect_sites,0)!==36)throw Error('wrong worktree declaration inventory');
rows.sort((a,b)=>a.line-b.line);
process.stdout.write(JSON.stringify({imports:inventory,rows}));
