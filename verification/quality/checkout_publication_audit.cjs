'use strict';
// Reviewed exact original publication bodies. Static AST only; fixture code is never evaluated.
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const profiles={
 'extraction.test.ts':{sha:'1627d502549b9ceafef84310977c4a925862ac429c689eb78621542aec84eb5a',lines:[6668,6704,6732,6757,6791,6806,6823,6837],helpers:['createTempDir','cleanupTempDir'],calls:['initSync','indexAll','getNodesInFile','close','getFiles','getFile','getChangedFiles','sync','indexFiles']},
 'integration/full-pipeline.test.ts':{sha:'e19c5316846fddf119d0d48d0634ff9e4cc170c31a8017ba1d68eac76b1e8cb3',lines:[93,187,227,253],helpers:['createTempDir','cleanupTempDir','generateSyntheticProject'],calls:['init','indexAll','getStats','reinitializeResolver','resolveReferences','searchNodes','getCallers','buildContext','sync','getNodesInFile','destroy']},
 'status-json.test.ts':{sha:'185e1cb31c12f34be9575ee7b79fac2c582eadcccfd5c23191ff73d61980eb4c',lines:[64,81,90,121],helpers:['runStatusJson'],calls:['initSync','indexAll','getLastIndexedAt','close','getIndexState']},
};
const digest=s=>crypto.createHash('sha256').update(s).digest('hex');
const profile=profiles[file];
if(!profile||digest(source)!==profile.sha||JSON.stringify(lines)!==JSON.stringify(profile.lines))throw Error('wrong publication audit source/declarations');
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('unparseable publication test');
const line=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
const text=n=>n.getText(sf);
const shape=n=>({line:line(n),sha256:digest(text(n))});
const helpers=new Map();
for(const stmt of sf.statements){
 if(ts.isFunctionDeclaration(stmt)&&profile.helpers.includes(stmt.name?.text)){
  if(helpers.has(stmt.name.text)||!stmt.body)throw Error('ambiguous publication helper');helpers.set(stmt.name.text,stmt);
 }
}
if(helpers.size!==profile.helpers.length)throw Error('missing publication helper');
const imports=sf.statements.filter(ts.isImportDeclaration).map(n=>({module:n.moduleSpecifier.text,...shape(n)}));
const warm=sf.statements.filter(ts.isExpressionStatement).map(n=>n.expression).filter(n=>ts.isCallExpression(n)&&text(n.expression)==='beforeAll');
if(file==='extraction.test.ts'){
 if(warm.length!==1||line(warm[0])!==25||!ts.isArrowFunction(warm[0].arguments[0])||!ts.isBlock(warm[0].arguments[0].body)
   ||JSON.stringify(warm[0].arguments[0].body.statements.map(text))!==JSON.stringify(['await initGrammars();','await loadAllGrammars();']))throw Error('wrong original grammar warmup');
}else if(warm.length)throw Error('unexpected publication warmup');
const bindings=[];
if(file==='status-json.test.ts'){
 for(const stmt of sf.statements.filter(ts.isVariableStatement))for(const d of stmt.declarationList.declarations){
  if(['BIN','PKG_VERSION'].includes(text(d.name)))bindings.push({name:text(d.name),...shape(d)});
 }
 if(bindings.length!==2)throw Error('missing original status launch/package binding');
}
const result=[],found=new Set(),reviewedGraph=new Set();
function audit(root,helpersUsed,methods,stack){
 let assertionCalls=0;const api=[];
 function visit(n){
  if(ts.isTypeNode(n))return;
  if(ts.isNewExpression(n))throw Error('unreviewed publication constructor');
  if(ts.isCallExpression(n)){
   const callee=n.expression;
   if(!(ts.isIdentifier(callee)||ts.isPropertyAccessExpression(callee)))throw Error('dynamic publication call');
   const name=text(callee);api.push({line:line(n),callee:name,sha256:digest(text(n))});
   if(name==='expect')assertionCalls++;
   if(name==='execFileSync'){
    if(file!=='status-json.test.ts'||root!==helpers.get('runStatusJson')||line(n)!==42
       ||text(n.arguments[0])!=='process.execPath'||text(n.arguments[1])!=="[BIN, 'status', '--json']")throw Error('unreviewed status child operation');
   }
   if(ts.isPropertyAccessExpression(callee)&&['cg','CodeGraph'].includes(text(callee.expression))){
    if(!profile.calls.includes(callee.name.text))throw Error('unreviewed graph API '+name);
    methods.add(name);reviewedGraph.add(callee.name.text);
   }
   if(ts.isIdentifier(callee)&&helpers.has(name)){
    if(stack.has(name))throw Error('recursive original helper');
    if(!helpersUsed.has(name)){
     const next=new Set(stack);next.add(name);helpersUsed.set(name,audit(helpers.get(name),helpersUsed,methods,next));
    }
   }
  }
  ts.forEachChild(n,visit);
 }
 visit(root);return {...shape(root),assertionCalls,api};
}
function site(n){
 const l=line(n);if(found.has(l)||n.arguments.length<2||!ts.isStringLiteralLike(n.arguments[0])||!ts.isArrowFunction(n.arguments[1]))throw Error('invalid publication test');found.add(l);
 const body=n.arguments[1];const hooks=[];
 for(let p=n.parent;p;p=p.parent){
  if(!ts.isBlock(p)||!ts.isCallExpression(p.parent?.parent)||text(p.parent.parent.expression)!=='describe')continue;
  for(const stmt of p.statements){
   if(!ts.isExpressionStatement(stmt)||!ts.isCallExpression(stmt.expression))continue;
   const call=stmt.expression;
   if(!['beforeEach','afterEach'].includes(text(call.expression)))continue;
   if(call.arguments.length!==1||!ts.isArrowFunction(call.arguments[0]))throw Error('invalid original publication hook');
   hooks.push({name:text(call.expression),body:call.arguments[0]});
  }
 }
 if(hooks.length!==2||hooks[0].name!=='beforeEach'||hooks[1].name!=='afterEach')throw Error('wrong publication hook closure');
 const helperAudit=new Map(),methods=new Set();const bodyAudit=audit(body,helperAudit,methods,new Set());
 const hookAudit=hooks.map(h=>({name:h.name,...audit(h.body,helperAudit,methods,new Set())}));
 if(bodyAudit.assertionCalls<1||hookAudit.some(h=>h.assertionCalls!==0)||[...helperAudit.values()].some(h=>h.assertionCalls!==0))throw Error('unreviewed publication assertion closure');
 result.push({line:l,body:bodyAudit,hooks:hookAudit,helpers:[...helperAudit.entries()].sort((a,b)=>a[0].localeCompare(b[0])),methods:[...methods].sort()});
}
function visit(n){if(ts.isCallExpression(n)&&profile.lines.includes(line(n))&&text(n.expression)==='it')site(n);ts.forEachChild(n,visit)}
visit(sf);
if(found.size!==lines.length||!profile.calls.every(x=>reviewedGraph.has(x)))throw Error('wrong publication API census');
const sum=result.reduce((a,x)=>a+x.body.assertionCalls,0);
if(sum!==({'extraction.test.ts':31,'integration/full-pipeline.test.ts':30,'status-json.test.ts':21}[file]))throw Error('wrong publication assertion census');
process.stdout.write(JSON.stringify({file,imports,bindings,warmup:warm.map(shape),rows:result.sort((a,b)=>a.line-b.line)}));
