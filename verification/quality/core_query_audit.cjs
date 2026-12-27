'use strict';
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const portalShard=file==='portal-code-search.test.ts';
const pathClassifiers={
 'generated-detection.test.ts':{name:'isGeneratedFile',module:'../src/extraction/generated-detection',counts:new Map([[21,6],[32,2],[37,8],[48,5]])},
 'is-test-file.test.ts':{name:'isTestFile',module:'../src/search/query-utils',counts:new Map([[24,4],[31,2],[36,8],[47,5],[56,3]])},
};
const pathClassifier=pathClassifiers[file];
const inventories={
 'generated-detection.test.ts':[['vitest',['describe','it','expect']],['../src/extraction/generated-detection',['isGeneratedFile']]],
 'is-test-file.test.ts':[['vitest',['describe','it','expect']],['../src/search/query-utils',['isTestFile']]],
 'portal-code-search.test.ts':[['vitest',['describe','it','expect']],['../src/portal/code-search',['buildSnippetBlocks','findMatchLines','suggestSymbols','searchSymbol','getFileForViewer','buildSymbolGraph','expandCallers','popularSymbolHint','PAGE_SIZE','type:CodeSearchStore','type:SymbolGraph','type:CallerExpansion']],['../src/types',['type:Node','type:Edge','type:SearchResult']]],
 'frontload-hook.test.ts':[['vitest',['describe','it','expect','beforeEach','afterEach']],['fs',['*fs']],['os',['*os']],['path',['*path']],['../src/directory',['planFrontload','findIndexedSubprojectRoots','isStructuralPrompt','hasStructuralKeyword','extractCodeTokens']]],
 'search-query-parser.test.ts':[['vitest',['describe','it','expect']],['../src/search/query-parser',['parseQuery','boundedEditDistance']]],
 'identifier-segments.test.ts':[['vitest',['describe','it','expect']],['../src/search/identifier-segments',['splitIdentifierSegments','extractProseCandidates','normalizeProseWord','segmentLookupVariants']]],
 'context-ranking.test.ts':[['vitest',['describe','it','expect','beforeEach','afterEach']],['fs',['*fs']],['path',['*path']],['os',['*os']],['../src/index',['default:CodeGraph']],['../src/context',['LOW_CONFIDENCE_MARKER']],['../src/search/query-utils',['isDistinctiveIdentifier','scorePathRelevance','deriveProjectNameTokens']]],
 'dynamic-boundaries.test.ts':[['vitest',['describe','it','expect','afterEach']],['fs',['*fs']],['path',['*path']],['os',['*os']],['../src/index',['default:CodeGraph']],['../src/mcp/tools',['ToolHandler']],['../src/mcp/dynamic-boundaries',['scanDynamicDispatch']]],
 'explore-output-budget.test.ts':[['vitest',['describe','it','expect','beforeAll','afterAll']],['fs',['*fs']],['path',['*path']],['os',['*os']],['../src/mcp/tools',['getExploreOutputBudget','getExploreBudget','normalizeQuerySpelling','ToolHandler']],['../src/index',['default:CodeGraph']]]
};
const operations={
 'generated-detection.test.ts':{isGeneratedFile:[1]},
 'is-test-file.test.ts':{isTestFile:[1]},
 'portal-code-search.test.ts':{findMatchLines:[2],buildSnippetBlocks:[2]},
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
 if(!ts.isStringLiteral(d.moduleSpecifier)||!c||
    (c.isTypeOnly&&!(portalShard&&d.moduleSpecifier.text==='../src/types'&&!c.name&&b&&ts.isNamedImports(b))))throw Error('unsupported core import');
 if(c.name)names.push('default:'+c.name.text);
 if(b&&ts.isNamespaceImport(b))names.push('*'+b.name.text);
 else if(b&&ts.isNamedImports(b))for(const e of b.elements){
  if(e.propertyName||(!portalShard&&e.isTypeOnly))throw Error('aliased core import');
  names.push((c.isTypeOnly||e.isTypeOnly?'type:':'')+e.name.text);
 }
 return [d.moduleSpecifier.text,names];
});
if(JSON.stringify(actual)!==JSON.stringify(inventory))throw Error('changed core import inventory');
const allowed=new Map(inventory.flatMap(([module,names])=>names.filter(n=>Object.hasOwn(arity,n)).map(n=>[n,module])));
const wanted=new Set(lines),found=new Set(),rows=[];
if(wanted.size!==lines.length)throw Error('duplicate core declaration');
if(pathClassifier&&JSON.stringify(lines)!==JSON.stringify([...pathClassifier.counts.keys()]))
 throw Error('wrong path classifier selection');
const line=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
const portalBodies=new Map([
 [42,'478b0a2038364bfddfbe814f427062f1dc3c0ccb76cfdde35ba32748f13b37a0'],
 [47,'7fac046b26aa406a895f18d322d2028506a36fddf579109108d43d02ece05cc3'],
 [54,'fd856114aa53635382806b030d2c9e5393869025b15bee7dda4e655ad4435c97'],
 [64,'56fbb03d8a062471dcc04f48ad7ce2691db6f1b19a9f0b9b0a591237c08b5699'],
 [71,'a699a1a3be6860b788f3e5c9308e602308d5f0f052c5027b01d5647f8323d983'],
 [78,'94900566ef10911d1c2c9c902149712bcc75dce2decaca753b2e09cc34fb34e2'],
]);
function hash(n){return crypto.createHash('sha256').update(n.getText(sf)).digest('hex');}
function declaration(n){const ds=checker.getSymbolAtLocation(n)?.declarations??[];return ds.length===1?ds[0]:null;}
function binding(n,module,name){
 if(!ts.isIdentifier(n)||n.text!==name)return false;
 const d=declaration(n);
 if(!d||!ts.isImportSpecifier(d)||d.propertyName||d.isTypeOnly)return false;
 let imp=d;while(imp&&!ts.isImportDeclaration(imp))imp=imp.parent;
 return !!imp&&!imp.importClause.isTypeOnly&&imp.moduleSpecifier.text===module;
}
function boundCall(n,module,name){
 return ts.isCallExpression(n)&&binding(n.expression,module,name);
}
function inside(n,body){return n.getStart(sf)>=body.getStart(sf)&&n.end<=body.end;}
function constDeclaration(n){
 return ts.isVariableDeclaration(n)&&ts.isVariableDeclarationList(n.parent)&&
    !!(n.parent.flags&ts.NodeFlags.Const)&&n.parent.declarations.length===1;
}
function numberLiteral(n,max){
 return ts.isNumericLiteral(n)&&/^\d+$/.test(n.getText(sf))&&
    Number.isSafeInteger(Number(n.text))&&Number(n.text)>=0&&Number(n.text)<=max;
}
// The whole selected source file contains only one direct registration and
// literal path/boolean matcher statements. No graph fixture, helper, dynamic
// path manipulation, discovery, or arbitrary assertion expression is admitted.
function pathSite(n){
 const {name,module,counts}=pathClassifier,l=line(n),body=n.arguments[1];
 if(found.has(l)||!boundCall(n,'vitest','it')||n.arguments.length!==2||
    !ts.isStringLiteralLike(n.arguments[0])||!ts.isArrowFunction(body)||body.parameters.length||
    !ts.isBlock(body.body)||body.modifiers?.length||!counts.has(l))throw Error('wrong literal path classifier declaration');
 found.add(l);
 const statement=n.parent,group=statement.parent,callback=group.parent,describe=callback.parent;
 if(!ts.isExpressionStatement(statement)||!ts.isBlock(group)||!ts.isArrowFunction(callback)||
    callback.parameters.length||callback.modifiers?.length||!boundCall(describe,'vitest','describe')||
    describe.arguments.length!==2||!ts.isStringLiteralLike(describe.arguments[0])||
    describe.arguments[0].text!==name||describe.arguments[1]!==callback||
    !ts.isExpressionStatement(describe.parent)||describe.parent.parent!==sf||
    sf.statements.filter(s=>!ts.isImportDeclaration(s)).length!==1||
    group.statements.length!==counts.size||
    !group.statements.every(s=>ts.isExpressionStatement(s)&&boundCall(s.expression,'vitest','it')&&counts.has(line(s.expression))))
   throw Error('unapproved path classifier source scope');
 if(body.body.statements.length!==counts.get(l))throw Error('changed path classifier assertion count');
 const calls=[];
 for(const s of body.body.statements){
  const matcher=s.expression;
  if(!ts.isExpressionStatement(s)||!ts.isCallExpression(matcher)||
     !ts.isPropertyAccessExpression(matcher.expression)||matcher.expression.name.text!=='toBe'||
     matcher.arguments.length!==1||![ts.SyntaxKind.TrueKeyword,ts.SyntaxKind.FalseKeyword].includes(matcher.arguments[0].kind))
    throw Error('unapproved path classifier matcher');
  const expect=matcher.expression.expression;
  if(!boundCall(expect,'vitest','expect')||expect.arguments.length!==1)throw Error('unapproved path classifier expect');
  const call=expect.arguments[0];
  if(!boundCall(call,module,name)||call.arguments.length!==1||!ts.isStringLiteral(call.arguments[0]))
    throw Error('unproved literal path classifier input');
  const value=call.arguments[0].text;
  if(value.length>4096||!value.split('/').every(part=>/^[A-Za-z0-9_.-]+$/.test(part)&&part!=='.'&&part!=='..'))
    throw Error('unproved canonical path classifier input');
  calls.push({name,arity:1,line:line(call)});
 }
 rows.push({line:l,imports:['expect',name].sort(),calls});
}
function portalSite(n){
 const l=line(n),body=n.arguments[1];
 if(found.has(l)||!boundCall(n,'vitest','it')||n.arguments.length!==2||
    !ts.isStringLiteralLike(n.arguments[0])||!ts.isArrowFunction(body)||body.parameters.length||
    !ts.isBlock(body.body)||portalBodies.get(l)!==hash(body))throw Error('unreviewed portal lexical declaration '+l);
 found.add(l);
 // Pin the actual pure fixture helper, not any function named "numbered".
 const candidates=sf.statements.filter(ts.isVariableStatement)
    .flatMap(s=>Array.from(s.declarationList.declarations))
    .filter(d=>ts.isIdentifier(d.name)&&d.name.text==='numbered');
 const helper=candidates[0];
 if(candidates.length!==1||!constDeclaration(helper)||line(helper)!==39||
    hash(helper)!=='1365879311dceb93044786d778398d6e1128c396c401c5ce6b528881af0b4e37')throw Error('unreviewed portal numbered helper');
 function numbered(call){
  return ts.isCallExpression(call)&&ts.isIdentifier(call.expression)&&declaration(call.expression)===helper&&
    call.arguments.length===1&&numberLiteral(call.arguments[0],200)&&Number(call.arguments[0].text)>0;
 }
 function lexical(call,name){
  if(!boundCall(call,'../src/portal/code-search',name)||call.arguments.length!==2)return false;
  const [linesArg,other]=call.arguments;
  if(!ts.isIdentifier(linesArg))return false;
  const d=declaration(linesArg);
  if(!d||!constDeclaration(d)||!inside(d,body)||!d.initializer)return false;
  if(name==='findMatchLines'){
   return ts.isArrayLiteralExpression(d.initializer)&&d.initializer.elements.every(ts.isStringLiteralLike)&&
     ts.isStringLiteralLike(other);
  }
  if(!numbered(d.initializer)||!ts.isArrayLiteralExpression(other)||
     !other.elements.every(x=>numberLiteral(x,Number(d.initializer.arguments[0].text)-1)))return false;
  const indices=other.elements.map(x=>Number(x.text));
  return indices.every((value,i)=>!i||indices[i-1]<value);
 }
 const calls=[],used=new Set();let loops=0;
 function audit(x){
  if(ts.isTypeNode(x))return;
  if(ts.isForStatement(x)){
   if(l!==78||++loops!==1||hash(x)!=='44aa1dc0e106c25cf3effe542b9a89e60a0c32604f92a47e9bdbe3ec0aca301d')
     throw Error('unreviewed portal bounded loop');
  }
  if(ts.isCallExpression(x)){
   if(lexical(x,'findMatchLines')||lexical(x,'buildSnippetBlocks')){
    calls.push({name:x.expression.text,arity:x.arguments.length,line:line(x)});used.add(x.expression.text);
   }else if(numbered(x)){
    // The full helper definition and its literal count are already checked.
   }else if(boundCall(x,'vitest','expect')&&x.arguments.length===1){
    used.add('expect');
   }else if(ts.isPropertyAccessExpression(x.expression)&&
       ['toEqual','toBe','toHaveLength','toBeGreaterThan'].includes(x.expression.name.text)&&
       boundCall(x.expression.expression,'vitest','expect')&&x.arguments.length===1){
    // Matchers are ordinary untouched original assertions.
   }else throw Error('unapproved portal lexical call '+line(x));
  }
  ts.forEachChild(x,audit);
 }
 audit(body);
 if(!used.has('expect')||calls.length!==1||loops!==(l===78?1:0))throw Error('incomplete portal lexical observation '+l);
 rows.push({line:l,imports:[...used].sort(),calls,numbered_helper:hash(helper),bounded_loop:loops===1});
}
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
function visit(n){if(ts.isCallExpression(n)&&wanted.has(line(n))&&n.expression.getText(sf)==='it')(pathClassifier?pathSite:portalShard?portalSite:site)(n);ts.forEachChild(n,visit);}
visit(sf);
if(found.size!==wanted.size)throw Error('missing core declaration');
rows.sort((a,b)=>a.line-b.line);
process.stdout.write(JSON.stringify({imports:inventory,rows}));
