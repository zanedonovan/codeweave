'use strict';
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file='extraction.test.ts',source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const objectFile=file==='object-literal-methods.test.ts';
if(file!=='extraction.test.ts'&&!objectFile)throw Error('unknown extraction source');
const opts={noLib:true,noResolve:true};
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('unparseable extraction source');
const host=ts.createCompilerHost(opts);host.getSourceFile=f=>f===file?sf:undefined;host.fileExists=f=>f===file;host.readFile=f=>f===file?source:undefined;
const checker=ts.createProgram([file],opts,host).getTypeChecker();
const inventory=objectFile?[['vitest',['describe','it','expect','beforeAll','afterEach']],['fs',['* as fs']],['path',['* as path']],['os',['* as os']],['../src',['CodeGraph']],['../src/extraction',['extractFromSource']],['../src/extraction/grammars',['initGrammars','loadAllGrammars']]]:[['vitest',['describe','it','expect','beforeAll','beforeEach','afterEach']],['fs',['* as fs']],['path',['* as path']],['os',['* as os']],['../src',['CodeGraph']],['../src/extraction',['extractFromSource','scanDirectory','buildDefaultIgnore','discoverEmbeddedRepoRoots','buildScopeIgnore']],['../src/extraction/grammars',['detectLanguage','isLanguageSupported','getSupportedLanguages','initGrammars','loadAllGrammars','isSourceFile']],['../src/extraction/languages/c-cpp',['stripCppTemplateArgs','blankCppExportMacros','blankCppInlineMacros','blankMetalAttributes','blankCudaConstructs','blankCppAnnotationMacroCalls','blankCppApiPrefixMacros','blankCppInlineAnnotationMacros','blankCLeadingAttrMacros','recoverMangledCppName']],['../src/utils',['normalizePath']]];
const actual=sf.statements.filter(ts.isImportDeclaration).map(d=>{
  const c=d.importClause,b=c?.namedBindings;
  if(!ts.isStringLiteral(d.moduleSpecifier)||!c||c.name||c.isTypeOnly||!b)throw Error('unsupported import declaration');
  return [d.moduleSpecifier.text,ts.isNamespaceImport(b)?['* as '+b.name.text]:[...b.elements].map(e=>{if(e.propertyName||e.isTypeOnly)throw Error('aliased/type import');return e.name.text;})];
});
if(JSON.stringify(actual)!==JSON.stringify(inventory))throw Error('changed extraction import inventory');
if(objectFile){
  const top=sf.statements.filter(s=>!ts.isImportDeclaration(s));
  if(top.length!==3||top.some(s=>!ts.isExpressionStatement(s)||!ts.isCallExpression(s.expression)))throw Error('unrecognized object-literal file setup');
  const [bootstrap,selected,other]=top.map(s=>s.expression);
  if(bootstrap.getText(sf)!=='beforeAll(async () => {\n  await initGrammars();\n  await loadAllGrammars();\n})')throw Error('unrecognized object-literal grammar setup');
  for(const [group,title] of [[selected,'object-literal method extraction'],[other,'object-literal method resolution (end-to-end)']]){
    if(group.expression.getText(sf)!=='describe'||group.arguments.length!==2||!ts.isStringLiteralLike(group.arguments[0])||group.arguments[0].text!==title||!ts.isArrowFunction(group.arguments[1])||!ts.isBlock(group.arguments[1].body))throw Error('unrecognized object-literal group');
  }
  const exact=selected.arguments[1].body.statements.map(s=>{
    if(!ts.isExpressionStatement(s)||!ts.isCallExpression(s.expression)||s.expression.expression.getText(sf)!=='it')throw Error('unexpected selected-group setup');
    return sf.getLineAndCharacterOfPosition(s.expression.getStart(sf)).line+1;
  });
  if(JSON.stringify(exact)!==JSON.stringify([40,75,94,110,120])||JSON.stringify(lines)!==JSON.stringify(exact))throw Error('unrecognized object-literal selector roster');
}

const allowed=new Map([['expect','vitest'],['extractFromSource','../src/extraction'],['detectLanguage','../src/extraction/grammars'],['isSourceFile','../src/extraction/grammars']]);
const outerAllowed=new Set(['3043:METAL','3337:denseReflectedHeader','3338:members','3339:i','3336:N','3399:CUDA','3818:namesOf','3818:code','3820:n','3821:n','3850:namesOf','3850:code','3852:n','3853:n','3883:callRefsOf','3883:body','3882:HEADER','3885:r','3886:r','3953:infoOf','3953:code','3955:n','3956:n','4016:namesOf','4016:code','4016:file','4018:n','4019:n','4244:instNames','4244:code','4246:r','4247:r','8290:sample','8415:code','9257:code','9341:code','10903:code','10980:code','11011:callRefsFrom','11012:from','11011:result','11012:n','11011:methodName','11014:r','11015:r']);
const wanted=new Set(lines),found=new Set(),rows=[];if(wanted.size!==lines.length)throw Error('duplicate extraction audit site');
const line=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
function auditTest(n){const l=line(n),body=n.arguments[1];if(found.has(l)||!ts.isStringLiteralLike(n.arguments[0])||!body||(!ts.isArrowFunction(body)&&!ts.isFunctionExpression(body)))throw Error('unsupported extraction test shape');found.add(l);
 const seen=new Set(),imports=new Set(),outer=new Set(),unresolved=new Set();
 function audit(x){if(seen.has(x))return;seen.add(x);
  if(ts.isCallExpression(x)){if(x.expression.kind===ts.SyntaxKind.ImportKeyword||ts.isElementAccessExpression(x.expression)||ts.isIdentifier(x.expression)&&['require','eval','Function'].includes(x.expression.text))throw Error('dynamic/unbridged source invocation at '+l);if(ts.isIdentifier(x.expression)&&((x.expression.text==='extractFromSource'&&x.arguments.length>3)||(x.expression.text==='detectLanguage'&&x.arguments.length>2)))throw Error('unbridged API arity');}
  if(ts.isNewExpression(x)&&x.expression.getText(sf)!=='Map')throw Error('unsupported constructor at '+l);
  if(ts.isIdentifier(x)){const symbol=checker.getSymbolAtLocation(x);if(!symbol){if(!ts.isPropertyAccessExpression(x.parent)||x.parent.expression===x){if(x.text!=='Map')throw Error('unresolved identifier '+l+':'+x.text);unresolved.add(x.text);}}
   else for(const d of symbol.declarations??[]){if(ts.isImportSpecifier(d)||ts.isNamespaceImport(d)||ts.isImportClause(d)){let imp=d;while(imp&&!ts.isImportDeclaration(imp))imp=imp.parent;if(!imp||allowed.get(x.text)!==imp.moduleSpecifier.text)throw Error('unbridged import binding '+l+':'+x.text);imports.add(x.text);}
    else if(d.getSourceFile()===sf&&!(d.getStart(sf)>=body.getStart(sf)&&d.end<=body.end)){
     if(ts.isVariableDeclaration(d)&&d.initializer||ts.isFunctionDeclaration(d)&&d.body||ts.isParameter(d)||ts.isBindingElement(d)){const key=line(d)+':'+d.name?.getText(sf);if(objectFile||!outerAllowed.has(key))throw Error('unreviewed helper closure '+l+':'+key);outer.add(key);if(ts.isVariableDeclaration(d))audit(d.initializer);else if(ts.isFunctionDeclaration(d))audit(d.body);}
    }
   }
  }ts.forEachChild(x,audit);
 }
 audit(body);if(!imports.has('expect')||![...imports].some(i=>i!=='expect'))throw Error('no pinned source API observation '+l);
 rows.push({line:l,imports:[...imports].sort(),outer:[...outer].sort(),unresolved:[...unresolved].sort()});
}
function visit(n){if(ts.isCallExpression(n)&&wanted.has(line(n))&&n.expression.getText(sf)==='it')auditTest(n);ts.forEachChild(n,visit);}visit(sf);
if(found.size!==wanted.size)throw Error('missing extraction audit site');rows.sort((a,b)=>a.line-b.line);process.stdout.write(JSON.stringify({imports:inventory,rows}));
