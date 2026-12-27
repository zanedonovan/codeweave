// Pinned original source closure, not a resolver and never executes test code.
'use strict';
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const expected=[2871,2893,2916,2938,2961,3005,3029,3052];
if(file!=='resolution.test.ts'||JSON.stringify(lines)!==JSON.stringify(expected))throw Error('wrong C/C++ include catalog selection');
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
const hookHashes=new Map([
 ['33:beforeEach','fef1498359755526b0ece5b9ae0b4e028e02e7ee1faa2e3c6070826085cd7cdd'],
 ['38:afterEach','00c6a0b5b372d41f7e39dec92b958e3e1d5953ce483ff3a635a30a52fb125b2f'],
 ['2867:afterEach','c96e504ab3a5bc88735b63c318dc8f9eb7d1b7226ea524c82d888c359e3496e5']]);
// Exact closures prevent approval of new executable expressions, matcher semantics,
// async changes or another scope under a familiar test title.
const bodyHashes=new Map([
 [2871,'28b3d8ecc3a1b9ed9bb4e3b8057a279bdf1d30ca549f5b4bcd3ebb099a3fc374'],
 [2893,'59ccd2535935216956546e4b4312b01db053e3cd9b22f9b00e21569de6517133'],
 [2916,'606b92f21921985f8f471d5676ea22bffdb4e8f0c269170efb1cc063441a0e66'],
 [2938,'d8332c17dba87cb063b3785a004963be1a2ceccd6695d446b09b015ebfe2477b'],
 [2961,'0bf1bb6dbf18888bd07054d0c19fbe054353a5dd2f9bbd12cd80e1815a3b4e39'],
 [3005,'8cacf96d76078b85f5fdaa8bf76089850f375c64131d0fca73cd6996fe6dc3ec'],
 [3029,'4cdaa176d126b358f81a17ca3a4a985f33205618530b62141e72160afe634ce8'],
 [3052,'7712dc567544108dc1b346cce33c6773a0c1f492a9fbc047ed41351bad62c407']]);
function direct(n,name,module){return ts.isCallExpression(n)&&ts.isIdentifier(n.expression)&&n.expression.text===name&&boundImport(n.expression,module)}
const logical=n=>ts.isStringLiteralLike(n)&&n.text.length<=1024&&n.text.split('/').every(p=>/^[A-Za-z0-9_.-]+$/.test(p)&&p!=='.'&&p!=='..');
function literalList(n,max){
 if(!ts.isArrowFunction(n)||n.parameters.length||!ts.isArrayLiteralExpression(n.body)||
    n.body.elements.length>max||!n.body.elements.every(logical))throw Error('unproved literal C/C++ catalog');
 const values=n.body.elements.map(x=>x.text);
 if(new Set(values).size!==values.length)throw Error('duplicate literal C/C++ catalog');
 return values;
}
function contextData(value,file,spelling){
 if(!ts.isObjectLiteralExpression(value))throw Error('nonliteral original C/C++ context');
 const fields=new Map();
 for(const p of value.properties){
  if(!ts.isPropertyAssignment(p)||!ts.isIdentifier(p.name)||fields.has(p.name.text))throw Error('nonliteral original C/C++ context field');
  fields.set(p.name.text,p.initializer);
 }
 const names=['getNodesInFile','getNodesByName','getNodesByQualifiedName','getNodesByKind','fileExists','readFile','getProjectRoot','getAllFiles'];
 if(fields.has('getCppIncludeDirs'))names.push('getCppIncludeDirs');
 if(JSON.stringify([...fields.keys()])!==JSON.stringify(names))throw Error('changed C/C++ context shape');
 for(const k of names.slice(0,4)){
  const a=fields.get(k);
  if(!ts.isArrowFunction(a)||a.parameters.length||!ts.isArrayLiteralExpression(a.body)||a.body.elements.length)throw Error('nonempty graph callback');
 }
 for(const [k,valid] of [['readFile',n=>n.kind===ts.SyntaxKind.NullKeyword],['getProjectRoot',n=>ts.isStringLiteralLike(n)&&n.text==='']]){
  const a=fields.get(k);
  if(!ts.isArrowFunction(a)||a.parameters.length||!valid(a.body))throw Error('unapproved rooted C/C++ callback');
 }
 const roster=literalList(fields.get('getAllFiles'),256),dirs=fields.has('getCppIncludeDirs')?literalList(fields.get('getCppIncludeDirs'),64):[];
 const predicate=fields.get('fileExists');let affirmative=[];
 if(!ts.isArrowFunction(predicate))throw Error('unproved fileExists authority');
 if(predicate.parameters.length===0&&predicate.body.kind===ts.SyntaxKind.FalseKeyword){
  if(roster.length)throw Error('constant false C/C++ context must be empty');
 } else {
  const b=predicate.body,p=predicate.parameters[0];
  if(predicate.parameters.length!==1||!ts.isIdentifier(p.name)||p.initializer||
     !ts.isBinaryExpression(b)||b.operatorToken.kind!==ts.SyntaxKind.EqualsEqualsEqualsToken||
     !ts.isIdentifier(b.left)||declaration(b.left)!==p||!logical(b.right))throw Error('unproved fileExists authority');
  affirmative=[b.right.text];
  if(affirmative[0]===file||!roster.includes(affirmative[0])||roster.some(r=>r!==file&&r!==affirmative[0]))
    throw Error('C/C++ predicate and inventory disagree');
 }
 return {roster,affirmative,dirs,file,spelling};
}
function constInit(statement,name){
 if(!ts.isVariableStatement(statement)||!(statement.declarationList.flags&ts.NodeFlags.Const)||
    statement.declarationList.declarations.length!==1)throw Error('nonliteral C/C++ declaration');
 const d=statement.declarationList.declarations[0];
 if(!ts.isIdentifier(d.name)||d.name.text!==name||!d.initializer)throw Error('wrong C/C++ local binding');
 return d;
}
const rows=[],found=new Set();
function site(n){
 const l=line(n),body=n.arguments[1];
 if(found.has(l)||!direct(n,'it','vitest')||n.arguments.length!==2||!ts.isStringLiteralLike(n.arguments[0])||
    !ts.isArrowFunction(body)||body.parameters.length||!ts.isBlock(body.body))throw Error('wrong C/C++ catalog declaration');
 found.add(l);
 const scopes=[sf];
 for(let p=n.parent;p;p=p.parent)if(ts.isBlock(p)&&ts.isCallExpression(p.parent?.parent)&&direct(p.parent.parent,'describe','vitest'))scopes.push(p);
 if(scopes.length!==3||line(scopes[1].parent.parent)!==2866||line(scopes[2].parent.parent)!==29)throw Error('wrong original C/C++ scope');
 const hooks=new Set();
 for(const scope of scopes)for(const statement of scope.statements??[]){
  if(ts.isImportDeclaration(statement)&&scope===sf)continue;
  if(ts.isVariableStatement(statement)&&scope===scopes[2]&&statement.declarationList.declarations.length===1){
   const d=statement.declarationList.declarations[0];
   if(['30:tempDir','31:cg'].includes(line(d)+':'+d.name.getText(sf))&&!d.initializer)continue;
  }
  if(!ts.isExpressionStatement(statement)||!ts.isCallExpression(statement.expression))throw Error('unapproved C/C++ registration');
  const c=statement.expression,name=c.expression.getText(sf);
  if(!['it','describe','beforeEach','afterEach'].includes(name)||!direct(c,name,'vitest'))throw Error('unapproved C/C++ registration');
  if(['beforeEach','afterEach'].includes(name)){
   const k=line(c)+':'+name;if(hookHashes.get(k)!==sha(c))throw Error('changed original C/C++ hook');
   if(line(c)===2867){
    const cb=c.arguments[0],inner=cb.body.statements[0]?.expression;
    if(!direct(inner,'clearCppIncludeDirCache','../src/resolution/import-resolver')||inner.arguments.length)
      throw Error('unproved original C/C++ cache reset');
   }
   hooks.add(k);
  }
 }
 if(hooks.size!==3)throw Error('missing original C/C++ hook');
 const statements=body.body.statements;let call,context=null;
 if(l===3052){
  if(statements.length!==6)throw Error('changed mapping source closure');
  const code=constInit(statements[0],'code');
  call=constInit(statements[1],'mappings').initializer;
  if(!ts.isStringLiteralLike(code.initializer)||Buffer.byteLength(code.initializer.text,'utf8')>1024*1024||
     !direct(call,'extractImportMappings','../src/resolution/import-resolver')||call.arguments.length!==3||
     !logical(call.arguments[0])||declaration(call.arguments[1])!==code||
     !ts.isStringLiteralLike(call.arguments[2])||call.arguments[2].text!=='cpp')throw Error('unproved literal C/C++ source');
 }else{
  if(statements.length!==3)throw Error('changed path source closure');
  const d=constInit(statements[0],'context');
  call=constInit(statements[1],'result').initializer;
  if(!direct(call,'resolveImportPath','../src/resolution/import-resolver')||call.arguments.length!==4||
     !logical(call.arguments[0])||!logical(call.arguments[1])||!ts.isStringLiteralLike(call.arguments[2])||
     !['c','cpp'].includes(call.arguments[2].text)||declaration(call.arguments[3])!==d)throw Error('unproved literal C/C++ search');
  context=contextData(d.initializer,call.arguments[1].text,call.arguments[0].text);
 }
 if(bodyHashes.get(l)!==sha(body))throw Error('changed original C/C++ body closure');
 const used=new Set();
 function visit(x){
  if(ts.isTypeNode(x))return;
  if(ts.isIdentifier(x)){
   if((ts.isPropertyAccessExpression(x.parent)&&x.parent.name===x)||(ts.isPropertyAssignment(x.parent)&&x.parent.name===x))return;
   const d=declaration(x);
   if(!d)throw Error('unresolved original C/C++ source binding');
   if(ts.isImportSpecifier(d)){
    if(!(x.text==='expect'&&boundImport(x,'vitest'))&&!(x===call.expression&&boundImport(x,'../src/resolution/import-resolver')))throw Error('foreign original C/C++ source binding');
    used.add(x.text);
   }else if(!inside(d,body))throw Error('external original C/C++ source binding');
  }
  ts.forEachChild(x,visit);
 }
 visit(body);
 if(!used.has('expect')||used.size!==2)throw Error('missing original C/C++ API closure');
 rows.push({line:l,imports:[...used].sort(),call:{name:call.expression.text,arity:call.arguments.length,line:line(call)},hooks:[...hooks].sort(),context});
}
function visit(n){if(ts.isCallExpression(n)&&expected.includes(line(n))&&n.expression.getText(sf)==='it')site(n);ts.forEachChild(n,visit);}
visit(sf);
if(found.size!==expected.length)throw Error('missing original C/C++ declarations');
rows.sort((a,b)=>a.line-b.line);
process.stdout.write(JSON.stringify({imports:inventory,rows}));
