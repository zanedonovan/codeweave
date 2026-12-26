// Pinned original directory/sync lexical closure. No evaluation of test code.
'use strict';
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const directory=file==='extraction.test.ts';
if(!directory&&file!=='sync.test.ts')throw Error('wrong checkout original');
const wantLines=directory?[6882,6898,6914,6932,6946,6970,7038,7064,7094,7113,7142,7166,7197,7234,7258,7279,7296]:
 [481,489,501,513,524,588,603,619,800,816,825,832];
if(JSON.stringify(lines)!==JSON.stringify(wantLines))throw Error('wrong checkout selection');
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('unparseable checkout source');
const opts={noLib:true,noResolve:true};
const host=ts.createCompilerHost(opts);host.getSourceFile=f=>f===file?sf:undefined;host.fileExists=f=>f===file;host.readFile=f=>f===file?source:undefined;
const checker=ts.createProgram([file],opts,host).getTypeChecker();
const inventory=directory?[
 ['vitest',['describe','it','expect','beforeAll','beforeEach','afterEach']],['fs',['* as fs']],['path',['* as path']],['os',['* as os']],
 ['../src',['CodeGraph']],['../src/extraction',['extractFromSource','scanDirectory','buildDefaultIgnore','discoverEmbeddedRepoRoots','buildScopeIgnore']],
 ['../src/extraction/grammars',['detectLanguage','isLanguageSupported','getSupportedLanguages','initGrammars','loadAllGrammars','isSourceFile']],
 ['../src/extraction/languages/c-cpp',['stripCppTemplateArgs','blankCppExportMacros','blankCppInlineMacros','blankMetalAttributes','blankCudaConstructs','blankCppAnnotationMacroCalls','blankCppApiPrefixMacros','blankCppInlineAnnotationMacros','blankCLeadingAttrMacros','recoverMangledCppName']],
 ['../src/utils',['normalizePath']]]:[
 ['vitest',['describe','it','expect','beforeEach','afterEach']],['fs',['* as fs']],['path',['* as path']],['os',['* as os']],['child_process',['execFileSync']],['../src/index',['default CodeGraph']]];
const actual=sf.statements.filter(ts.isImportDeclaration).map(d=>{
 const c=d.importClause,b=c?.namedBindings;
 if(!ts.isStringLiteral(d.moduleSpecifier)||!c||c.isTypeOnly)throw Error('unsupported checkout import');
 if(c.name){if(b)throw Error('mixed checkout import');return [d.moduleSpecifier.text,['default '+c.name.text]]}
 if(!b)throw Error('missing checkout import binding');
 const names=ts.isNamespaceImport(b)?['* as '+b.name.text]:[...b.elements].map(e=>{
  if(e.propertyName||e.isTypeOnly)throw Error('aliased/type checkout import');return e.name.text;
 });
 return [d.moduleSpecifier.text,names];
});
if(JSON.stringify(actual)!==JSON.stringify(inventory))throw Error('changed checkout import inventory');
const allowed=new Map([['expect','vitest'],['fs','fs'],['path','path'],['os','os'],...(directory?[
 ['scanDirectory','../src/extraction'],['buildDefaultIgnore','../src/extraction'],['discoverEmbeddedRepoRoots','../src/extraction'],['buildScopeIgnore','../src/extraction'],
 ['initGrammars','../src/extraction/grammars'],['loadAllGrammars','../src/extraction/grammars']]:[['CodeGraph','../src/index']])]);
const line=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
const inside=(d,b)=>d.getStart(sf)>=b.getStart(sf)&&d.end<=b.end;
const helperNames=directory?new Set(['31:createTempDir','36:cleanupTempDir','7013:makeRepo']):
 new Set(['451:write','455:callersOf','552:write','556:greetDef','562:greetCallers','773:snapshot']);
const outerNames=directory?new Set(['6872:tempDir','6960:tempDir','7011:tempDir','7187:tempDir']):
 new Set(['448:testDir','449:cg','549:testDir','550:cg','770:testDir','771:cg']);
const namespaceMethods={fs:new Set(['mkdtempSync','mkdirSync','writeFileSync','existsSync','rmSync','readdirSync','unlinkSync']),
 path:new Set(['join']),os:new Set(['tmpdir']),Buffer:new Set(['from','concat']),JSON:new Set(['stringify']),CodeGraph:new Set(['initSync'])};
const graphMethods=new Set(['indexAll','destroy','sync','getStats','getPendingReferenceCount','searchNodes','getCallers','getChangedFiles']);
const dataMethods=new Set(['every','includes','some','startsWith','ignores','map','find','sort','join','filter']);
const matcherMethods=new Set(['toContain','toBe','toHaveLength','toEqual','toThrow','toBeUndefined','toBeGreaterThan']);
const directDirectory=new Set(['scanDirectory','buildDefaultIgnore','discoverEmbeddedRepoRoots','buildScopeIgnore','createTempDir','cleanupTempDir','makeRepo','git','execFileSync']);
const directSync=new Set(['write','callersOf','greetDef','greetCallers','snapshot']);
const warmup=sf.statements.filter(ts.isExpressionStatement).map(s=>s.expression).filter(e=>ts.isCallExpression(e)&&e.expression.getText(sf)==='beforeAll');
let globals=[];
if(directory){
 if(warmup.length!==1||line(warmup[0])!==25||!ts.isArrowFunction(warmup[0].arguments[0]))throw Error('wrong grammar warmup hook');
 const callback=warmup[0].arguments[0];
 if(!ts.isBlock(callback.body)||JSON.stringify(callback.body.statements.map(s=>s.getText(sf)))!==JSON.stringify(['await initGrammars();','await loadAllGrammars();']))throw Error('unreviewed grammar warmup');
 globals=[callback];
}else if(warmup.length)throw Error('unexpected sync global hook');
const wanted=new Set(lines),found=new Set(),rows=[];
function expectCall(n){
 if(ts.isPropertyAccessExpression(n)&&n.name.text==='not')n=n.expression;
 return ts.isCallExpression(n)&&ts.isIdentifier(n.expression)&&n.expression.text==='expect';
}
function localGitBinding(identifier){
 const ds=checker.getSymbolAtLocation(identifier)?.declarations;
 if(!ds||ds.length!==1)return false;
 const d=ds[0];
 if(!ts.isBindingElement(d)||!ts.isObjectBindingPattern(d.parent)||!ts.isVariableDeclaration(d.parent.parent))return false;
 const i=d.parent.parent.initializer;
 return ts.isAwaitExpression(i)&&ts.isCallExpression(i.expression)&&i.expression.expression.kind===ts.SyntaxKind.ImportKeyword&&i.expression.arguments.length===1&&ts.isStringLiteral(i.expression.arguments[0])&&i.expression.arguments[0].text==='child_process';
}
function site(n){
 const l=line(n),body=n.arguments[1];
 if(found.has(l)||!ts.isStringLiteralLike(n.arguments[0])||!body||(!ts.isArrowFunction(body)&&!ts.isFunctionExpression(body)))throw Error('wrong checkout body');
 found.add(l);
 const hooks=[];
 for(let p=n.parent;p;p=p.parent){
  if(!ts.isBlock(p)||!ts.isCallExpression(p.parent?.parent)||p.parent.parent.expression.getText(sf)!=='describe')continue;
  for(const statement of p.statements){
   if(!ts.isExpressionStatement(statement)||!ts.isCallExpression(statement.expression))continue;
   const call=statement.expression,name=call.expression.getText(sf);
   if(!['beforeEach','afterEach'].includes(name))continue;
   if(call.arguments.length!==1||!ts.isArrowFunction(call.arguments[0]))throw Error('unsupported checkout hook');
   hooks.push(call.arguments[0]);
  }
 }
 const expectedHooks=directory?(l<6970?[6874,6878]:l===6970?[6962,6966]:l<7197?[7025,7029]:[7189,7193]):
   (l<588?[462,476]:l<800?[567,583]:[785,795]);
 if(JSON.stringify(hooks.map(line).sort((a,b)=>a-b))!==JSON.stringify(expectedHooks))throw Error('wrong checkout hook closure '+l);
 const roots=[body,...hooks,...globals],seen=new Set(),imports=new Set(),outer=new Set(),methods=new Set(),helpers=new Set(),unresolved=new Set(),dynamic=new Set();
 let assertions=0,hookAssertions=0;
 function audit(x){
  if(seen.has(x))return;seen.add(x);
  if(ts.isTypeNode(x))return;
  if(ts.isNewExpression(x)||ts.isForOfStatement(x)||ts.isForStatement(x)||ts.isWhileStatement(x)||ts.isDoStatement(x)||ts.isForInStatement(x))throw Error('unreviewed checkout repetition/constructor '+l);
  if(ts.isElementAccessExpression(x)&&!(directory&&x.getText(sf)==='files[0]'))throw Error('unreviewed checkout element access '+l);
  if(ts.isCallExpression(x)){
   const e=x.expression;
   if(e.kind===ts.SyntaxKind.ImportKeyword){
    if(!directory||x.arguments.length!==1||!ts.isStringLiteral(x.arguments[0])||x.arguments[0].text!=='child_process')throw Error('foreign dynamic checkout import');
    dynamic.add('child_process');
   }else if(ts.isIdentifier(e)){
    if(e.text==='expect'){
     if(inside(x,body))assertions++;
     else if(hooks.some(b=>inside(x,b))&&line(x)===580&&!directory)hookAssertions++;
     else throw Error('unexpected assertion outside original body');
    }else if(directory&&['initGrammars','loadAllGrammars'].includes(e.text)){
     if(!globals.some(b=>inside(x,b)))throw Error('grammar API outside warmup');
    }else if((directory?directDirectory:directSync).has(e.text)){
     if(e.text==='execFileSync'){
      if(!localGitBinding(e)||!ts.isStringLiteral(x.arguments[0])||x.arguments[0].text!=='git')throw Error('foreign child process');
     }
     if(e.text==='git'){
      const d=checker.getSymbolAtLocation(e)?.declarations;
      if(!d||d.length!==1||!ts.isVariableDeclaration(d[0])||!ts.isArrowFunction(d[0].initializer))throw Error('wrong local Git helper');
     }
     methods.add('direct.'+e.text);
    }else throw Error('unbridged checkout invocation '+l+':'+e.text);
   }else if(ts.isPropertyAccessExpression(e)){
    const owner=e.expression.getText(sf),name=e.name.text;
    if(Object.hasOwn(namespaceMethods,owner)){
     if(!namespaceMethods[owner].has(name))throw Error('unbridged checkout namespace '+owner+'.'+name);
     methods.add(owner+'.'+name);
    }else if(owner==='cg'||owner==='g'){
     if(directory||!graphMethods.has(name))throw Error('unbridged sync method '+name);
     const ds=checker.getSymbolAtLocation(e.expression)?.declarations;
     if(!ds||ds.length!==1||!(owner==='cg'?ts.isVariableDeclaration(ds[0])&&outerNames.has(line(ds[0])+':cg'):ts.isParameter(ds[0])&&line(ds[0])===773&&name==='searchNodes'))throw Error('shadowed sync graph owner');
     methods.add(owner+'.'+name);
    }else if(expectCall(e.expression)){
     if(!matcherMethods.has(name))throw Error('unreviewed checkout matcher '+name);methods.add('expect.'+name);
    }else if(dataMethods.has(name))methods.add('data.'+name);
    else throw Error('unbridged checkout method '+l+':'+owner+'.'+name);
   }else throw Error('dynamic checkout call');
  }
  if(ts.isIdentifier(x)){
   if(ts.isPropertyAccessExpression(x.parent)&&x.parent.name===x)return;
   if(ts.isPropertyAssignment(x.parent)&&x.parent.name===x&&!ts.isComputedPropertyName(x.parent.name))return;
   const sym=checker.getSymbolAtLocation(x);
   if(!sym){
    if(!['Buffer','JSON','undefined'].includes(x.text))throw Error('unresolved checkout identifier '+l+':'+x.text);
    unresolved.add(x.text);
   }else for(const d of sym.declarations??[]){
    if(ts.isImportSpecifier(d)||ts.isNamespaceImport(d)||ts.isImportClause(d)){
     let imp=d;while(imp&&!ts.isImportDeclaration(imp))imp=imp.parent;
     if(!imp||allowed.get(x.text)!==imp.moduleSpecifier.text)throw Error('unbridged checkout import '+l+':'+x.text);
     imports.add(x.text);
    }else if(d.getSourceFile()===sf&&!roots.some(b=>inside(d,b))){
     const key=line(d)+':'+d.name?.getText(sf);
     if(helperNames.has(key)&&(ts.isFunctionDeclaration(d)||ts.isVariableDeclaration(d)&&ts.isArrowFunction(d.initializer))){
      helpers.add(key); roots.push(d);audit(d);
     }else{
      if(!ts.isVariableDeclaration(d)||d.initializer||!outerNames.has(key))throw Error('unreviewed checkout outer binding '+l+':'+x.text+':'+key);
      outer.add(key);
     }
    }
   }
  }
  ts.forEachChild(x,audit);
 }
 for(const r of roots)audit(r);
 const expectedHook=!directory&&[588,603,619].includes(l)?1:0;
 if(assertions<1||hookAssertions!==expectedHook||!imports.has('expect')||
    !(directory?(imports.has('scanDirectory')||imports.has('buildDefaultIgnore'))&&imports.has('initGrammars')&&imports.has('loadAllGrammars'):imports.has('CodeGraph')))throw Error('wrong checkout assertion/API closure '+l);
 rows.push({line:l,expect_sites:assertions,hook_assertions:hookAssertions,imports:[...imports].sort(),
  outer:[...outer].sort(),helpers:[...helpers].sort(),unresolved:[...unresolved].sort(),methods:[...methods].sort(),
  hooks:expectedHooks,dynamic:[...dynamic].sort(),grammar_warmup:directory?[25]:[]});
}
function visit(n){if(ts.isCallExpression(n)&&wanted.has(line(n))&&n.expression.getText(sf)==='it')site(n);ts.forEachChild(n,visit)}
visit(sf);
if(found.size!==wanted.size||rows.reduce((n,r)=>n+r.expect_sites,0)!==(directory?46:35))throw Error('wrong checkout source inventory');
rows.sort((a,b)=>a.line-b.line);
process.stdout.write(JSON.stringify({imports:inventory,rows}));
