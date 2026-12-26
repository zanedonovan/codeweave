// Pinned original source closure, not a resolver and never executes test code.
'use strict';
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const expected=[534,556,578,597,645,653,660,667,677,690,695,701,707,721];
if(file!=='resolution.test.ts'||JSON.stringify(lines)!==JSON.stringify(expected))throw Error('wrong import catalog selection');
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('unparseable import catalog original');
const opts={noLib:true,noResolve:true};
const host=ts.createCompilerHost(opts);host.getSourceFile=f=>f===file?sf:undefined;host.fileExists=f=>f===file;host.readFile=f=>f===file?source:undefined;
const checker=ts.createProgram([file],opts,host).getTypeChecker();
const inventory=[
 ['vitest',['describe','it','expect','beforeEach','afterEach'],false],
 ['fs',['* as fs'],false],['path',['* as path'],false],['os',['* as os'],false],
 ['../src',['CodeGraph'],false],['../src/types',['Node','UnresolvedReference'],false],
 ['../src/resolution',['ReferenceResolver','createResolver','ResolutionContext'],false],
 ['../src/resolution/name-matcher',['matchReference','resolveMethodOnType','matchByQualifiedName','preferCallSiteFile','matchMethodCall'],false],
 ['../src/resolution/import-resolver',['resolveImportPath','extractImportMappings','resolveJvmImport','loadCppIncludeDirs','clearCppIncludeDirCache','isPhpIncludePathRef'],false],
 ['../src/resolution/types',['UnresolvedRef'],true],
 ['../src/resolution/frameworks',['detectFrameworks','getAllFrameworkResolvers'],false],
 ['../src/db/queries',['QueryBuilder'],false],['../src/db',['DatabaseConnection'],false]];
const actual=sf.statements.filter(ts.isImportDeclaration).map(d=>{
 const c=d.importClause,b=c?.namedBindings;
 if(!ts.isStringLiteral(d.moduleSpecifier)||!c||c.name||!b)throw Error('unsupported import catalog original import');
 const names=ts.isNamespaceImport(b)?['* as '+b.name.text]:[...b.elements].map(e=>{
  if(e.propertyName||e.isTypeOnly)throw Error('aliased import catalog original binding');return e.name.text;
 });
 return [d.moduleSpecifier.text,names,c.isTypeOnly];
});
if(JSON.stringify(actual)!==JSON.stringify(inventory))throw Error('changed import catalog import inventory');
const line=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
const sha=n=>crypto.createHash('sha256').update(n.getText(sf)).digest('hex');
const inside=(d,b)=>d.getStart(sf)>=b.getStart(sf)&&d.end<=b.end;
const declaration=n=>{const ds=checker.getSymbolAtLocation(n)?.declarations??[];return ds.length===1?ds[0]:null};
function boundImport(n,module){let d=declaration(n);if(!d||!ts.isImportSpecifier(d))return false;
 while(d&&!ts.isImportDeclaration(d))d=d.parent;
 return d?.moduleSpecifier.text===module;}
const allowed=new Map([['resolveImportPath',4],['extractImportMappings',3],['resolveJvmImport',2]]);
const helperHashes=new Map([
 ['620:makeContext','aa689304b88d55a20573396f2023acb4fde88d18449747bdebbcc28ed825abb4'],
 ['630:node','a96b191bc71b9aa4132fd1f94779465b85e3f551982f8b8ddc66320a8c5e6b50'],
 ['636:importRef','b6028dfae9f34548d82a71d47153590bc5ed3cade829709d667ff82205f4d903']]);
const hookHashes=new Map([
 ['33:beforeEach','fef1498359755526b0ece5b9ae0b4e028e02e7ee1faa2e3c6070826085cd7cdd'],
 ['38:afterEach','00c6a0b5b372d41f7e39dec92b958e3e1d5953ce483ff3a635a30a52fb125b2f']]);
function direct(n,name,module){return ts.isCallExpression(n)&&ts.isIdentifier(n.expression)&&n.expression.text===name&&boundImport(n.expression,module)}
function literalRoster(context,l) {
 if(!ts.isObjectLiteralExpression(context))throw Error('nonliteral original import context '+l);
 const props=new Map();
 for(const p of context.properties){
  if(!ts.isPropertyAssignment(p)||!ts.isIdentifier(p.name)||props.has(p.name.text))throw Error('nonliteral original import context field');
  props.set(p.name.text,p.initializer);
 }
 const names=['getNodesInFile','getNodesByName','getNodesByQualifiedName','getNodesByKind','fileExists','readFile','getProjectRoot','getAllFiles'];
 if(JSON.stringify([...props.keys()])!==JSON.stringify(names))throw Error('changed original context shape');
 const files=props.get('getAllFiles'),check=props.get('fileExists');
 if(!ts.isArrowFunction(files)||files.parameters.length!==0||!ts.isArrayLiteralExpression(files.body)||
    !files.body.elements.every(ts.isStringLiteralLike)||!ts.isArrowFunction(check)||check.parameters.length!==1||
    !ts.isIdentifier(check.parameters[0].name))throw Error('nonliteral file catalog');
 const roster=files.body.elements.map(n=>n.text),observed=[];
 function terms(e){
  if(ts.isBinaryExpression(e)&&e.operatorToken.kind===ts.SyntaxKind.BarBarToken){terms(e.left);terms(e.right);return;}
  if(!ts.isBinaryExpression(e)||e.operatorToken.kind!==ts.SyntaxKind.EqualsEqualsEqualsToken||
     !ts.isIdentifier(e.left)||declaration(e.left)!==check.parameters[0]||!ts.isStringLiteralLike(e.right))throw Error('unproved original fileExists expression');
  observed.push(e.right.text);
 }
 terms(check.body);
 if(roster.length!==2||new Set(roster).size!==roster.length||JSON.stringify(roster)!==JSON.stringify(observed))throw Error('context file roster disagreement');
 // All other callbacks are original empty data, not a second resolver.
 for(const k of names.filter(n=>!['fileExists','getAllFiles'].includes(n))){
  const p=props.get(k);
  if(!ts.isArrowFunction(p)||p.parameters.length!==0||!(ts.isArrayLiteralExpression(p.body)&&p.body.elements.length===0||p.body.kind===ts.SyntaxKind.NullKeyword||ts.isStringLiteralLike(p.body)&&p.body.text===''))throw Error('unexpected original context callback');
 }
 return roster;
}
const found=new Set(),rows=[];
function site(n){
 const l=line(n),body=n.arguments[1];
 if(found.has(l)||!direct(n,'it','vitest')||n.arguments.length!==2||!ts.isStringLiteralLike(n.arguments[0])||!ts.isArrowFunction(body)||body.parameters.length)throw Error('wrong import catalog declaration');
 found.add(l);
 const scopes=[sf];
 for(let p=n.parent;p;p=p.parent){
  if(ts.isBlock(p)&&ts.isCallExpression(p.parent?.parent)&&direct(p.parent.parent,'describe','vitest'))scopes.push(p);
 }
 if(scopes.length!==3||line(scopes[1].parent.parent)!==(l<=597?533:617)||line(scopes[2].parent.parent)!==29)throw Error('wrong original import scope');
 const hooks=new Set(),helpers=new Set();
 for(const scope of scopes)for(const statement of scope.statements??[]){
  if(ts.isImportDeclaration(statement)&&scope===sf)continue;
  if(ts.isVariableStatement(statement)){
   if(statement.declarationList.declarations.length!==1)throw Error('unexpected outer import declarations');
   const d=statement.declarationList.declarations[0],k=line(d)+':'+d.name.getText(sf);
   if(scope===scopes[2]&&['30:tempDir','31:cg'].includes(k)&&!d.initializer)continue;
   if(scope===scopes[1]&&(statement.declarationList.flags&ts.NodeFlags.Const)&&helperHashes.get(k)===sha(d)){helpers.add(k);continue;}
   throw Error('unreviewed outer import binding '+k);
  }
  if(!ts.isExpressionStatement(statement)||!ts.isCallExpression(statement.expression))throw Error('unsupported registration-side expression');
  const call=statement.expression,name=call.expression.getText(sf);
  if(!['it','describe','beforeEach','afterEach'].includes(name)||!direct(call,name,'vitest'))throw Error('unreviewed import registration');
  if(['beforeEach','afterEach'].includes(name)){
   const k=line(call)+':'+name;if(!hookHashes.has(k)||hookHashes.get(k)!==sha(call))throw Error('changed original import hook');
   hooks.add(k);
  }
 }
 if(hooks.size!==2||helpers.size!==(l<=597?0:3))throw Error('missing original import closure');
 const used=new Set(),calls=[],rosters=[];
 function catalogCall(c){return ts.isCallExpression(c)&&ts.isIdentifier(c.expression)&&allowed.has(c.expression.text)&&boundImport(c.expression,'../src/resolution/import-resolver');}
 function audit(x){
  if(ts.isTypeNode(x))return;
  if(ts.isNewExpression(x)||ts.isElementAccessExpression(x))throw Error('unapproved import catalog operation');
  if(ts.isCallExpression(x)){
   const e=x.expression;
   if(catalogCall(x)){
    const name=e.text;if(x.arguments.length!==allowed.get(name))throw Error('wrong import catalog arity');
    if(name==='resolveImportPath'){
     const d=declaration(x.arguments[3]);if(!d||!ts.isVariableDeclaration(d)||!inside(d,body)||!d.initializer||
       !x.arguments.slice(0,3).every(ts.isStringLiteralLike))throw Error('wrong literal path fixture');
     rosters.push(literalRoster(d.initializer,l));
    }else if(name==='extractImportMappings'){
     const d=declaration(x.arguments[1]);if(!d||!ts.isVariableDeclaration(d)||!inside(d,body)||!d.initializer||
       !ts.isStringLiteralLike(d.initializer)||![x.arguments[0],x.arguments[2]].every(ts.isStringLiteralLike))throw Error('wrong literal import source');
    }
    calls.push({name,arity:x.arguments.length,line:line(x)});
   }else if(ts.isIdentifier(e)){
    const d=declaration(e),key=d&&line(d)+':'+e.text;
    if(!(e.text==='expect'&&boundImport(e,'vitest'))&&!(key&&helpers.has(key)&&helperHashes.get(key)===sha(d)))throw Error('unapproved direct import call');
   }else if(ts.isPropertyAccessExpression(e)){
    const receiver=e.expression,method=e.name.text;
    let base=receiver;while(ts.isPropertyAccessExpression(base)&&base.name.text==='not')base=base.expression;
    const matcher=direct(base,'expect','vitest')&&['toBe','toBeNull','toBeGreaterThan'].includes(method);
    let some=false;
    if(method==='some'&&ts.isIdentifier(receiver)){
     const d=declaration(receiver);
     some=!!(d&&ts.isVariableDeclaration(d)&&inside(d,body)&&d.initializer&&catalogCall(d.initializer)&&d.initializer.expression.getText(sf)==='extractImportMappings');
    }
    if(!matcher&&!some)throw Error('unapproved import catalog method '+method);
   }else throw Error('unapproved dynamic import catalog call');
  }
  if(ts.isIdentifier(x)){
   if((ts.isPropertyAccessExpression(x.parent)&&x.parent.name===x)||(ts.isPropertyAssignment(x.parent)&&x.parent.name===x))return;
   const d=declaration(x);
   if(!d)throw Error('unresolved import source binding '+x.text);
   if(ts.isImportSpecifier(d)){
    if(!(x.text==='expect'&&boundImport(x,'vitest'))&&!(allowed.has(x.text)&&boundImport(x,'../src/resolution/import-resolver')))throw Error('foreign import source binding '+x.text);
    used.add(x.text);
   }else if(!inside(d,body)&&!(helpers.has(line(d)+':'+x.text)&&helperHashes.get(line(d)+':'+x.text)===sha(d)))throw Error('unapproved external import binding '+x.text);
  }
  ts.forEachChild(x,audit);
 }
 audit(body);
 if(!used.has('expect')||!calls.length||rosters.length!==(l<=556?1:0))throw Error('no original import API evidence');
 rows.push({line:l,imports:[...used].sort(),calls,hooks:[...hooks].sort(),helpers:[...helpers].sort(),rosters});
}
function visit(n){if(ts.isCallExpression(n)&&expected.includes(line(n))&&n.expression.getText(sf)==='it')site(n);ts.forEachChild(n,visit);}
visit(sf);
if(found.size!==expected.length)throw Error('missing original import declarations');
rows.sort((a,b)=>a.line-b.line);
process.stdout.write(JSON.stringify({imports:inventory,rows}));
