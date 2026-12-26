// Lexical closure of the unchanged original graph declarations. No execution of test bodies.
'use strict';
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
if(file!=='graph.test.ts')throw Error('wrong graph source');
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('unparseable graph source');
const opts={noLib:true,noResolve:true};
const host=ts.createCompilerHost(opts);host.getSourceFile=f=>f===file?sf:undefined;host.fileExists=f=>f===file;host.readFile=f=>f===file?source:undefined;
const checker=ts.createProgram([file],opts,host).getTypeChecker();
const inventory=[['vitest',['describe','it','expect','beforeEach','afterEach']],['fs',['* as fs']],['path',['* as path']],['os',['* as os']],
 ['../src/index',['default CodeGraph']],['../src/types',['Node','Edge']],['../src/graph/traversal',['GraphTraverser']]];
const actual=sf.statements.filter(ts.isImportDeclaration).map(d=>{
 const c=d.importClause,b=c?.namedBindings;
 if(!ts.isStringLiteral(d.moduleSpecifier)||!c||c.isTypeOnly)throw Error('unsupported graph import');
 if(c.name){if(b)throw Error('mixed graph import');return [d.moduleSpecifier.text,['default '+c.name.text]]}
 if(!b)throw Error('missing graph import binding');
 const names=ts.isNamespaceImport(b)?['* as '+b.name.text]:[...b.elements].map(e=>{
  if(e.propertyName||e.isTypeOnly)throw Error('aliased/type graph import');return e.name.text;
 });
 return [d.moduleSpecifier.text,names];
});
if(JSON.stringify(actual)!==JSON.stringify(inventory))throw Error('changed graph imports');
const allowed=new Map([['expect','vitest'],['fs','fs'],['path','path'],['os','os'],['CodeGraph','../src/index'],['GraphTraverser','../src/graph/traversal']]);
const graphMethods=new Set(['indexAll','resolveReferences','destroy','getNodesByKind','getStats','traverse','getContext','getCallGraph','getTypeHierarchy','findUsages','findPath','getAncestors','getChildren','getFileDependencies','getFileDependents','findCircularDependencies','findDeadCode','getNodeMetrics']);
const inlineMethods=new Set(['traverseBFS','traverseDFS','getCallers','getCallees','getImpactRadius']);
const namespaceMethods={fs:new Set(['mkdtempSync','mkdirSync','writeFileSync','existsSync','rmSync']),path:new Set(['join']),os:new Set(['tmpdir']),
 CodeGraph:new Set(['initSync']),Array:new Set(['isArray']),console:new Set(['log'])};
const dataMethods=new Set(['find','map','some','filter','sort','has','get','set','includes','push']);
const matcherMethods=new Set(['toBeDefined','toBeNull','toContain','toBeGreaterThan','toBeGreaterThanOrEqual','toBe','toBeLessThanOrEqual','toThrow','toHaveLength','toEqual','toHaveProperty']);
const wanted=new Set(lines),found=new Set(),rows=[];
const line=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
const inside=(d,b)=>d.getStart(sf)>=b.getStart(sf)&&d.end<=b.end;
const indexed=[147,165,179,197,216,222,239,253,262,356,380,389,403,425,433,439,445,454,463,476];
const inline=[557,571,580,589,597,609,618];
if(wanted.size!==lines.length||JSON.stringify(lines)!==JSON.stringify([...indexed,...inline]))throw Error('wrong graph declaration census');
const functions=new Map();
for(const decl of sf.statements.filter(ts.isFunctionDeclaration)){
 if(!decl.name||!['509:tNode','525:tGraph'].includes(line(decl)+':'+decl.name.text)||functions.has(decl.name.text))throw Error('unknown graph helper');
 functions.set(decl.name.text,decl);
}
if(functions.size!==2)throw Error('missing graph helpers');
function expectCall(n){
 if(ts.isPropertyAccessExpression(n)&&['not','rejects'].includes(n.name.text))n=n.expression;
 return ts.isCallExpression(n)&&ts.isIdentifier(n.expression)&&n.expression.text==='expect';
}
function site(n){
 const l=line(n),body=n.arguments[1],isInline=inline.includes(l);
 if(found.has(l)||!ts.isStringLiteralLike(n.arguments[0])||!body||(!ts.isArrowFunction(body)&&!ts.isFunctionExpression(body)))throw Error('wrong graph test shape');
 found.add(l);
 const scopes=[];
 for(let p=n.parent;p;p=p.parent){
  if(!ts.isBlock(p)||!ts.isCallExpression(p.parent?.parent)||p.parent.parent.expression.getText(sf)!=='describe')continue;
  for(const statement of p.statements){
   if(!ts.isExpressionStatement(statement)||!ts.isCallExpression(statement.expression))continue;
   const call=statement.expression,name=call.expression.getText(sf);
   if(!['beforeEach','afterEach'].includes(name))continue;
   if(call.arguments.length!==1||!ts.isArrowFunction(call.arguments[0]))throw Error('unsupported graph hook');
   scopes.push(call.arguments[0]);
  }
 }
 if(JSON.stringify(scopes.map(line).sort((a,b)=>a-b))!==JSON.stringify(isInline?[]:[27,137]))throw Error('wrong graph hook closure');
 const roots=[body,...scopes,...(isInline?[...functions.values()]:[])],seen=new Set(),imports=new Set(),outer=new Set(),methods=new Set(),unresolved=new Set();
 let loop=false,sites=0;
 function audit(x){
  if(seen.has(x))return;seen.add(x);
  if(ts.isTypeNode(x))return;
  if(ts.isForOfStatement(x)&&inside(x,body)){
   if(l!==445||loop||x.initializer.getText(sf)!=='const f'||!ts.isArrayLiteralExpression(x.expression)||
      JSON.stringify([...x.expression.elements].map(e=>ts.isStringLiteral(e)?e.text:null))!==JSON.stringify(['src/main.ts','src/utils.ts','src/base.ts','src/derived.ts'])||
      !ts.isBlock(x.statement)||x.statement.statements.length!==2)throw Error('wrong graph assertion loop');
   loop=true;
  }else if(inside(x,body)&&(ts.isForStatement(x)||ts.isForInStatement(x)||ts.isWhileStatement(x)||ts.isDoStatement(x)))throw Error('unexpected graph assertion loop');
  if(ts.isElementAccessExpression(x)&&x.getText(sf)!=='functions[0]')throw Error('unsupported graph element access '+l);
  if(ts.isNewExpression(x)){
   if(!isInline||!ts.isIdentifier(x.expression)||!['Map','Set','GraphTraverser'].includes(x.expression.text))throw Error('unbridged graph constructor');
   methods.add('new '+x.expression.text);
  }
  if(ts.isCallExpression(x)){
   const e=x.expression;
   if(ts.isIdentifier(e)){
    if(e.text==='expect'){if(inside(x,body))sites++}
    else if(!isInline||!functions.has(e.text)||checker.getSymbolAtLocation(e)?.declarations?.[0]!==functions.get(e.text))throw Error('unbridged graph direct invocation '+l+':'+e.text);
   }else if(ts.isPropertyAccessExpression(e)){
    const owner=e.expression.getText(sf),name=e.name.text;
    if(Object.hasOwn(namespaceMethods,owner)){
     if(!namespaceMethods[owner].has(name))throw Error('unbridged graph namespace '+owner+'.'+name);
     methods.add(owner+'.'+name);
    }else if(owner==='cg'){
     if(!graphMethods.has(name))throw Error('unbridged graph method '+name);
     const decl=checker.getSymbolAtLocation(e.expression)?.declarations;
     if(!decl||decl.length!==1||!ts.isVariableDeclaration(decl[0])||line(decl[0])!==25)throw Error('shadowed graph owner');
     methods.add('cg.'+name);
    }else if(expectCall(e.expression)){
     if(!matcherMethods.has(name))throw Error('unreviewed graph matcher '+name);methods.add('expect.'+name);
    }else if(isInline&&inlineMethods.has(name)&&ts.isCallExpression(e.expression)&&e.expression.expression.getText(sf)==='tGraph'){
     methods.add('GraphTraverser.'+name);
    }else if(dataMethods.has(name))methods.add('data.'+name);
    else throw Error('unbridged graph invocation '+l+':'+name);
   }else throw Error('dynamic graph invocation');
  }
  if(ts.isIdentifier(x)){
   if(ts.isPropertyAccessExpression(x.parent)&&x.parent.name===x)return;
   if(ts.isPropertyAssignment(x.parent)&&x.parent.name===x&&!ts.isComputedPropertyName(x.parent.name))return;
   const sym=checker.getSymbolAtLocation(x);
   if(!sym){
    if(!['Array','console','Map','Set'].includes(x.text))throw Error('unresolved graph identifier '+l+':'+x.text);
    unresolved.add(x.text);
   }else for(const d of sym.declarations??[]){
    if(ts.isImportSpecifier(d)||ts.isNamespaceImport(d)||ts.isImportClause(d)){
     let imp=d;while(imp&&!ts.isImportDeclaration(imp))imp=imp.parent;
     if(!imp||allowed.get(x.text)!==imp.moduleSpecifier.text)throw Error('unbridged graph import '+l+':'+x.text);
     imports.add(x.text);
    }else if(d.getSourceFile()===sf&&!roots.some(b=>inside(d,b))){
     if(!ts.isVariableDeclaration(d)||d.initializer||!['24:testDir','25:cg'].includes(line(d)+':'+d.name.getText(sf)))throw Error('unreviewed graph outer binding '+l+':'+x.text);
     outer.add(line(d)+':'+d.name.getText(sf));
    }
   }
  }
  ts.forEachChild(x,audit);
 }
 for(const r of roots)audit(r);
 if(!imports.has('expect')||!imports.has(isInline?'GraphTraverser':'CodeGraph')||sites<1||loop!==(l===445))throw Error('missing original graph assertion closure '+l);
 if(l===445&&sites!==2)throw Error('wrong graph loop static count');
 rows.push({line:l,fixture:isInline?'inline-original':'indexed-source',expect_sites:sites,runtime_ceiling:loop?8:sites,
  imports:[...imports].sort(),outer:[...outer].sort(),unresolved:[...unresolved].sort(),methods:[...methods].sort(),
  hooks:scopes.map(line).sort((a,b)=>a-b),helpers:isInline?[509,525]:[]});
}
function visit(n){if(ts.isCallExpression(n)&&wanted.has(line(n))&&n.expression.getText(sf)==='it')site(n);ts.forEachChild(n,visit)}
visit(sf);
if(found.size!==wanted.size||rows.reduce((n,r)=>n+r.expect_sites,0)!==51)throw Error('incomplete graph audit');
rows.sort((a,b)=>a.line-b.line);
process.stdout.write(JSON.stringify({imports:inventory,rows}));
