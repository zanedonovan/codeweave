'use strict';
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const inventories={
 'frontload-hook.test.ts':[['vitest',['describe','it','expect','beforeEach','afterEach']],['fs',['*fs']],['os',['*os']],['path',['*path']],['../src/directory',['planFrontload','findIndexedSubprojectRoots','isStructuralPrompt','hasStructuralKeyword','extractCodeTokens']]],
 'search-query-parser.test.ts':[['vitest',['describe','it','expect']],['../src/search/query-parser',['parseQuery','boundedEditDistance']]],
 'identifier-segments.test.ts':[['vitest',['describe','it','expect']],['../src/search/identifier-segments',['splitIdentifierSegments','extractProseCandidates','normalizeProseWord','segmentLookupVariants']]],
 'context-ranking.test.ts':[['vitest',['describe','it','expect','beforeEach','afterEach']],['fs',['*fs']],['path',['*path']],['os',['*os']],['../src/index',['default:CodeGraph']],['../src/context',['LOW_CONFIDENCE_MARKER']],['../src/search/query-utils',['isDistinctiveIdentifier','scorePathRelevance','deriveProjectNameTokens']]],
 'dynamic-boundaries.test.ts':[['vitest',['describe','it','expect','afterEach']],['fs',['*fs']],['path',['*path']],['os',['*os']],['../src/index',['default:CodeGraph']],['../src/mcp/tools',['ToolHandler']],['../src/mcp/dynamic-boundaries',['scanDynamicDispatch']]],
 'explore-output-budget.test.ts':[['vitest',['describe','it','expect','beforeAll','afterAll']],['fs',['*fs']],['path',['*path']],['os',['*os']],['../src/mcp/tools',['getExploreOutputBudget','getExploreBudget','normalizeQuerySpelling','ToolHandler']],['../src/index',['default:CodeGraph']]]
};
const operations={
 'frontload-hook.test.ts':{isStructuralPrompt:[1],hasStructuralKeyword:[1],extractCodeTokens:[1]},
 'search-query-parser.test.ts':{'parseQuery':[1],'boundedEditDistance':[3]},
 'identifier-segments.test.ts':{'splitIdentifierSegments':[1],'extractProseCandidates':[1],'normalizeProseWord':[1],'segmentLookupVariants':[1]},
 'context-ranking.test.ts':{'isDistinctiveIdentifier':[1],'scorePathRelevance':[2,3]},
 'dynamic-boundaries.test.ts':{'scanDynamicDispatch':[3]},
 'explore-output-budget.test.ts':{'normalizeQuerySpelling':[1]}
};
const inventory=inventories[file],arity=operations[file];
if(!inventory||!arity)throw Error('unknown core query source file');
const opts={noLib:true,noResolve:true};
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('unparseable core query original');
const host=ts.createCompilerHost(opts);host.getSourceFile=f=>f===file?sf:undefined;host.fileExists=f=>f===file;host.readFile=f=>f===file?source:undefined;
const checker=ts.createProgram([file],opts,host).getTypeChecker();
const actual=sf.statements.filter(ts.isImportDeclaration).map(d=>{
 const c=d.importClause,b=c?.namedBindings,names=[];
 if(!ts.isStringLiteral(d.moduleSpecifier)||!c||c.isTypeOnly)throw Error('unsupported core import');
 if(c.name)names.push('default:'+c.name.text);
 if(b&&ts.isNamespaceImport(b))names.push('*'+b.name.text);
 else if(b&&ts.isNamedImports(b))for(const e of b.elements){if(e.propertyName||e.isTypeOnly)throw Error('aliased core import');names.push(e.name.text);}
 return [d.moduleSpecifier.text,names];
});
if(JSON.stringify(actual)!==JSON.stringify(inventory))throw Error('changed core import inventory');
const allowed=new Map(inventory.flatMap(([module,names])=>names.filter(n=>Object.hasOwn(arity,n)).map(n=>[n,module])));
const wanted=new Set(lines),found=new Set(),rows=[];
if(wanted.size!==lines.length)throw Error('duplicate core declaration');
const line=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
function site(n) {
 const l=line(n),body=n.arguments[1];
 if(found.has(l)||!ts.isStringLiteralLike(n.arguments[0])||!body||(!ts.isArrowFunction(body)&&!ts.isFunctionExpression(body)))throw Error('wrong core body');
 found.add(l);
 const used=new Set(),calls=[];
 const matchers=new Set(['toBe','toEqual','toContain','toHaveLength','toBeUndefined','toBeGreaterThan','toBeGreaterThanOrEqual','toBeLessThan']);
 function expectChain(x){while(ts.isPropertyAccessExpression(x))x=x.expression;return ts.isCallExpression(x)&&ts.isIdentifier(x.expression)&&x.expression.text==='expect';}
 function literalSet(x){return ts.isNewExpression(x)&&ts.isIdentifier(x.expression)&&x.expression.text==='Set'&&!checker.getSymbolAtLocation(x.expression)&&x.arguments?.length===1&&ts.isArrayLiteralExpression(x.arguments[0])&&x.arguments[0].elements.every(ts.isStringLiteralLike);}
 function literalReceiver(e,method){return method==='repeat'&&ts.isStringLiteralLike(e)||method==='join'&&(ts.isArrayLiteralExpression(e)||ts.isCallExpression(e)&&ts.isPropertyAccessExpression(e.expression)&&e.expression.expression.getText(sf)==='Array'&&e.expression.name.text==='from');}
 function parserResult(e,method){if(file!=='search-query-parser.test.ts'||!ts.isPropertyAccessExpression(e)||!ts.isIdentifier(e.expression)||!((method==='sort'&&e.name.text==='kinds')||(method==='includes'&&e.name.text==='text')))return false; const ds=checker.getSymbolAtLocation(e.expression)?.declarations??[];return ds.length===1&&ts.isVariableDeclaration(ds[0])&&ds[0].getStart(sf)>=body.getStart(sf)&&ds[0].initializer&&ts.isCallExpression(ds[0].initializer)&&ds[0].initializer.expression.getText(sf)==='parseQuery';}
 // This shard cannot touch the imported discovery functions or any graph/
 // filesystem helper. Its only non-matcher method is no-argument sort on
 // the immediate result of the imported native token extractor.
 const promptShard=file==='frontload-hook.test.ts';
 function importedCall(x,module,name){
  if(!ts.isCallExpression(x)||!ts.isIdentifier(x.expression)||x.expression.text!==name)return false;
  const ds=checker.getSymbolAtLocation(x.expression)?.declarations??[];
  if(ds.length!==1||!ts.isImportSpecifier(ds[0])||ds[0].propertyName)return false;
  let imp=ds[0];while(imp&&!ts.isImportDeclaration(imp))imp=imp.parent;
  return !!imp&&imp.moduleSpecifier.text===module;
 }
 function promptCall(x){
  return ts.isCallExpression(x)&&ts.isIdentifier(x.expression)&&allowed.get(x.expression.text)==='../src/directory'&&
    importedCall(x,'../src/directory',x.expression.text)&&x.arguments.length===1&&ts.isStringLiteralLike(x.arguments[0]);
 }
 function promptSort(x){
  return ts.isPropertyAccessExpression(x.expression)&&x.expression.name.text==='sort'&&!x.arguments.length&&
    promptCall(x.expression.expression)&&x.expression.expression.expression.text==='extractCodeTokens';
 }
 function audit(x) {
  if(ts.isTypeNode(x))return;
  if(ts.isNewExpression(x)&&(promptShard||!literalSet(x)))throw Error('unsupported core constructor '+l);
  if(ts.isCallExpression(x)){
   const e=x.expression;
   if(e.kind===ts.SyntaxKind.ImportKeyword||ts.isElementAccessExpression(e)||ts.isIdentifier(e)&&['require','eval','Function'].includes(e.text))throw Error('unbridged dynamic core invocation '+l);
   if(ts.isPropertyAccessExpression(e)){
    const method=e.name.text,recv=e.expression;
    const builtin=ts.isIdentifier(recv)&&!checker.getSymbolAtLocation(recv)&&((recv.text==='Array'&&method==='from'&&x.arguments.length===2)||(recv.text==='String'&&method==='fromCharCode'&&x.arguments.length===1));
    const matcher=matchers.has(method)&&expectChain(recv);
    if(promptShard?!(promptSort(x)||matcher):!builtin&&!literalReceiver(recv,method)&&!parserResult(recv,method)&&!matcher)throw Error('unsupported core method '+l+':'+e.getText(sf));
   }else if(!ts.isIdentifier(e)||!(e.text==='expect'||allowed.has(e.text)))throw Error('unapproved direct core invocation '+l+':'+e.getText(sf));
   else if(promptShard&&!(promptCall(x)||importedCall(x,'vitest','expect')&&x.arguments.length===1))throw Error('unbridged prompt binding or input '+l+':'+e.getText(sf));
  }
  if(ts.isIdentifier(x)){
   if(ts.isPropertyAccessExpression(x.parent)&&x.parent.name===x)return;
   if(ts.isPropertyAssignment(x.parent)&&x.parent.name===x)return;
   const symbol=checker.getSymbolAtLocation(x);
   if(!symbol){
    const p=x.parent;
    if(ts.isPropertyAccessExpression(p)&&p.expression===x&&((x.text==='Array'&&p.name.text==='from')||(x.text==='String'&&p.name.text==='fromCharCode')))return;
    if(x.text==='Set'&&ts.isNewExpression(p)&&literalSet(p))return;
    throw Error('unresolved core identifier '+l+':'+x.text);
   }
   for(const d of symbol.declarations??[]){
    if(ts.isImportSpecifier(d)||ts.isNamespaceImport(d)||ts.isImportClause(d)){
     let imp=d;while(imp&&!ts.isImportDeclaration(imp))imp=imp.parent;
     if(!imp||!(x.text==='expect'&&imp.moduleSpecifier.text==='vitest'||allowed.get(x.text)===imp.moduleSpecifier.text))throw Error('unbridged core binding '+l+':'+x.text);
     if(allowed.has(x.text)){
      const c=x.parent;if(!ts.isCallExpression(c)||c.expression!==x||!arity[x.text].includes(c.arguments.length))throw Error('unbridged core value/arity '+l+':'+x.text);
      calls.push({name:x.text,arity:c.arguments.length,line:line(c)});
     }
     used.add(x.text);
    }else if(d.getSourceFile()===sf && !(d.getStart(sf)>=body.getStart(sf)&&d.end<=body.end)){
     if(ts.isVariableDeclaration(d)||ts.isFunctionDeclaration(d)||ts.isParameter(d)||ts.isBindingElement(d))throw Error('unreviewed outer core binding '+l+':'+x.text);
    }
   }
  }
  ts.forEachChild(x,audit);
 }
 audit(body);
 if(!used.has('expect')||!calls.length)throw Error('no source core API observation '+l);
 rows.push({line:l,imports:[...used].sort(),calls});
}
function visit(n){if(ts.isCallExpression(n)&&wanted.has(line(n))&&n.expression.getText(sf)==='it')site(n);ts.forEachChild(n,visit);}
visit(sf);
if(found.size!==wanted.size)throw Error('missing core declaration');
rows.sort((a,b)=>a.line-b.line);
process.stdout.write(JSON.stringify({imports:inventory,rows}));
