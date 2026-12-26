'use strict';
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const opts={noLib:true,noResolve:true};
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('unparseable extraction source');
const host=ts.createCompilerHost(opts);host.getSourceFile=f=>f===file?sf:undefined;host.fileExists=f=>f===file;host.readFile=f=>f===file?source:undefined;
const checker=ts.createProgram([file],opts,host).getTypeChecker();
const extractionInventory=[['vitest',['describe','it','expect','beforeAll','beforeEach','afterEach']],['fs',['* as fs']],['path',['* as path']],['os',['* as os']],['../src',['CodeGraph']],['../src/extraction',['extractFromSource','scanDirectory','buildDefaultIgnore','discoverEmbeddedRepoRoots','buildScopeIgnore']],['../src/extraction/grammars',['detectLanguage','isLanguageSupported','getSupportedLanguages','initGrammars','loadAllGrammars','isSourceFile']],['../src/extraction/languages/c-cpp',['stripCppTemplateArgs','blankCppExportMacros','blankCppInlineMacros','blankMetalAttributes','blankCudaConstructs','blankCppAnnotationMacroCalls','blankCppApiPrefixMacros','blankCppInlineAnnotationMacros','blankCLeadingAttrMacros','recoverMangledCppName']],['../src/utils',['normalizePath']]];
const cppInventory=[['vitest',['describe','it','expect','beforeAll'],false],['../src/extraction',['extractFromSource'],false],['../src/extraction/grammars',['initGrammars','loadAllGrammars'],false],['../src/types',['Node'],true]];
const inventory=file==='extraction.test.ts'?extractionInventory.map(x=>[...x,false]):file==='cpp-preparse-defusal.test.ts'?cppInventory:null;
if(!inventory)throw Error('wrong preparse source file');
const actual=sf.statements.filter(ts.isImportDeclaration).map(d=>{
  const c=d.importClause,b=c?.namedBindings;
  if(!ts.isStringLiteral(d.moduleSpecifier)||!c||c.name||!b)throw Error('unsupported import declaration');
  return [d.moduleSpecifier.text,ts.isNamespaceImport(b)?['* as '+b.name.text]:[...b.elements].map(e=>{if(e.propertyName||e.isTypeOnly)throw Error('aliased/type import');return e.name.text;}),c.isTypeOnly];
});
if(JSON.stringify(actual)!==JSON.stringify(inventory))throw Error('changed extraction import inventory');
const direct=['stripCppTemplateArgs','blankCppExportMacros','blankCppInlineMacros','blankMetalAttributes','blankCudaConstructs','blankCppAnnotationMacroCalls','blankCppApiPrefixMacros','blankCppInlineAnnotationMacros','blankCLeadingAttrMacros','recoverMangledCppName'];
const allowed=new Map([['expect','vitest'],['extractFromSource','../src/extraction'],['detectLanguage','../src/extraction/grammars'],['isSourceFile','../src/extraction/grammars'],['isLanguageSupported','../src/extraction/grammars'],['getSupportedLanguages','../src/extraction/grammars'],['initGrammars','../src/extraction/grammars'],['loadAllGrammars','../src/extraction/grammars'],...direct.map(n=>[n,'../src/extraction/languages/c-cpp'])]);
const dynamic={11178:['blankCCplusplusGuardBodies'],11208:['blankLoneMacroLines'],11226:['blankCStatementMacroCalls'],11252:['blankCTrailingParamAttrMacros'],11265:['blankCKernelAnnotations'],11291:['blankCParameterizedAnnotationMacros'],11316:['blankCTypeKeywordArgs'],11352:['blankCFileScopePrefixedDeclMacros'],11373:['rewriteCPrefixedDeclMacroInitializers'],11391:['blankCVaArgQualifiedTypeArgs'],11400:['blankCNamedVariadicDefineDots'],11411:['blankCSandwichedAnnotations','blankCAutoInference'],11432:['blankCStatementMacroCalls'],11456:['extractFromSource']};
const outerAllowed=new Set(file==='cpp-preparse-defusal.test.ts'?['40:nodesOf','40:code','40:file','41:byName','41:nodes','41:name','41:n','44:HEADER','108:CASCADE']:[]);
const topHooks=sf.statements.filter(ts.isExpressionStatement).map(x=>x.expression).filter(x=>ts.isCallExpression(x)&&x.expression.getText(sf)==='beforeAll');
if(topHooks.length!==1||topHooks[0].arguments.length!==1||!ts.isArrowFunction(topHooks[0].arguments[0]))throw Error('unexpected preparse bootstrap');
const bootstrap=topHooks[0].arguments[0];
if(bootstrap.body.getText(sf).replace(/\s+/g,'')!=='{awaitinitGrammars();awaitloadAllGrammars();}')throw Error('changed preparse bootstrap');
const wanted=new Set(lines),found=new Set(),rows=[];if(wanted.size!==lines.length)throw Error('duplicate extraction audit site');
const line=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
function auditTest(n){const l=line(n),body=n.arguments[1];if(found.has(l)||!ts.isStringLiteralLike(n.arguments[0])||!body||(!ts.isArrowFunction(body)&&!ts.isFunctionExpression(body)))throw Error('unsupported extraction test shape');found.add(l);
 const seen=new Set(),imports=new Set(),outer=new Set(),unresolved=new Set(),approvedDynamic=new Map(),calls=[];
 const roots=[body,bootstrap],inside=(d,b)=>d.getStart(sf)>=b.getStart(sf)&&d.end<=b.end;
 const arity=n=>n==='extractFromSource'?[2,3]:n==='detectLanguage'?[1,2]:n==='getSupportedLanguages'||n==='initGrammars'||n==='loadAllGrammars'?[0]:[1];
 function observe(x,name){
    const c=x.parent;if(!ts.isCallExpression(c)||c.expression!==x||!arity(name).includes(c.arguments.length))throw Error('unapproved source API value/arity '+l+':'+name);
    calls.push({name,arity:c.arguments.length,line:line(c)});
 }
 function audit(x){if(seen.has(x))return;seen.add(x);
  if(ts.isTypeNode(x))return;
  if(ts.isCallExpression(x)){
    const e=x.expression;
    if(e.kind===ts.SyntaxKind.ImportKeyword){
      const names=dynamic[l],aw=x.parent,dec=aw?.parent;
      const module=l===11456?'../src/extraction':'../src/extraction/languages/c-cpp';
      if(file!=='extraction.test.ts'||!names||approvedDynamic.size||x.arguments.length!==1||!ts.isStringLiteral(x.arguments[0])||x.arguments[0].text!==module||!ts.isAwaitExpression(aw)||!ts.isVariableDeclaration(dec)||dec.initializer!==aw||!ts.isObjectBindingPattern(dec.name)||!(dec.parent.flags&ts.NodeFlags.Const)||!inside(dec,body))throw Error('unbridged dynamic import '+l);
      const elements=[...dec.name.elements];
      if(JSON.stringify(elements.map(y=>y.name.getText(sf)))!==JSON.stringify(names)||elements.some(y=>y.propertyName||y.dotDotDotToken||y.initializer||!ts.isIdentifier(y.name)))throw Error('changed exact dynamic bindings '+l);
      for(const binding of elements)approvedDynamic.set(binding,binding.name.text);
    }else if(ts.isElementAccessExpression(e)||ts.isIdentifier(e)&&['require','eval','Function'].includes(e.text))throw Error('dynamic/unbridged source invocation at '+l);
  }
  if(ts.isNewExpression(x))throw Error('unsupported constructor at '+l);
  if(ts.isIdentifier(x)){
   if(ts.isPropertyAccessExpression(x.parent)&&x.parent.name===x)return;
   if(ts.isPropertyAssignment(x.parent)&&x.parent.name===x)return;
   const symbol=checker.getSymbolAtLocation(x);
   if(!symbol){if(!['JSON','Object'].includes(x.text))throw Error('unresolved identifier '+l+':'+x.text);unresolved.add(x.text);}
   else for(const d of symbol.declarations??[]){
    if(ts.isImportSpecifier(d)||ts.isNamespaceImport(d)||ts.isImportClause(d)){
      let imp=d;while(imp&&!ts.isImportDeclaration(imp))imp=imp.parent;
      if(!imp||allowed.get(x.text)!==imp.moduleSpecifier.text)throw Error('unbridged import binding '+l+':'+x.text);
      imports.add(x.text);if(x.text!=='expect')observe(x,x.text);
    }else if(approvedDynamic.has(d)){
      const name=approvedDynamic.get(d);
      if(x!==d.name){imports.add(name);observe(x,name);}
    }else if(d.getSourceFile()===sf&&!roots.some(r=>inside(d,r))){
      if(ts.isVariableDeclaration(d)&&d.initializer||ts.isFunctionDeclaration(d)&&d.body||ts.isParameter(d)||ts.isBindingElement(d)){
       const key=line(d)+':'+d.name?.getText(sf);if(!outerAllowed.has(key))throw Error('unreviewed helper closure '+l+':'+key);
       outer.add(key);roots.push(d);if(ts.isVariableDeclaration(d))audit(d.initializer);else if(ts.isFunctionDeclaration(d))audit(d.body);
      }
    }
   }
  }ts.forEachChild(x,audit);
 }
 audit(bootstrap);audit(body);
 const bodyCalls=calls.filter(c=>c.name!=='initGrammars'&&c.name!=='loadAllGrammars');
 if(!imports.has('expect')||!bodyCalls.length||file==='extraction.test.ts'&&dynamic[l]&&JSON.stringify([...approvedDynamic.values()])!==JSON.stringify(dynamic[l]))throw Error('no pinned preparse API observation '+l);
 rows.push({line:l,imports:[...imports].sort(),outer:[...outer].sort(),unresolved:[...unresolved].sort(),calls,exactDynamic:[...approvedDynamic.values()]});
}
function visit(n){if(ts.isCallExpression(n)&&wanted.has(line(n))&&n.expression.getText(sf)==='it')auditTest(n);ts.forEachChild(n,visit);}visit(sf);
if(found.size!==wanted.size)throw Error('missing extraction audit site');rows.sort((a,b)=>a.line-b.line);process.stdout.write(JSON.stringify({imports:inventory,rows}));
