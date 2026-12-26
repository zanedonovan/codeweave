// Static exact source and closure audit; never executes a test.
'use strict';
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const plans={
 'node-file-view.test.ts':['9b9b395f3fd383ce7c1ae4b8d9e3fffc85c44f56213cf9aa643efa8296523f2a',[66,76,82,90,95,102,108,116,122],[28,58],['24:dir','25:cg','26:h'],['63:text'],[55],[]],
 'explore-blast-radius.test.ts':['87f176f6acc89b4bbd58271e3f141d7d71777cfddb0cc92a81eeff905b8a07be',[84,97,108,117],[30,79],['26:testDir','27:cg','28:handler'],[],[76],[]],
 'explore-corroboration-ranking.test.ts':['28249883456fab5d8a676e66ba16037c3c06763378e19f849e36329860d74c22',[110,120],[55,105],['51:testDir','52:cg','53:handler'],['41:sourcedFiles'],[102],[43,69]],
 'explore-nl-stopword-collision.test.ts':['27b0eaa09a44c9f64d3ba3286d5001cbe6620529a5f3130b7ca9e8bd04477cb5',[109,120,128],[50,98],['46:testDir','47:cg','48:handler'],['36:sourcedFiles','103:explore'],[95],[38]],
 'field-name-retrieval.test.ts':['1ce91d4ef62ce075c63310617ed8b5d26254d9f3e41375892512995161f9359a',[89,103],[37,84],['33:testDir','34:cg','35:handler'],[],[81],[72]],
 'dynamic-boundaries.test.ts':['3330e3e039c7b1e0e5d24c62ea3c78930d4ed5ab42220067300439d059e70394',[160,192,215,235,272,287,365,379,394],[155],['139:testDir','140:cg','141:handler'],['143:setup'],[152],[147]],
 'explore-output-budget.test.ts':['a9a7911ec121fe955b68f3ac2e7af221238f4d3c5f3013e0097a82b7f31b38e7',[204,212,222,230,243,252],[153,188],['149:testDir','150:cg','151:handler'],[],[185],[162,174]]
};
const basePlan=plans[file];
if(!basePlan||crypto.createHash('sha256').update(source).digest('hex')!==basePlan[0]||JSON.stringify(lines)!==JSON.stringify(basePlan[1]))throw Error('wrong public MCP original pin');
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('unparseable original');
const opts={noLib:true,noResolve:true},host=ts.createCompilerHost(opts);
host.getSourceFile=f=>f===file?sf:undefined;host.fileExists=f=>f===file;host.readFile=f=>f===file?source:undefined;
const checker=ts.createProgram([file],opts,host).getTypeChecker();
const dynamic=file==='dynamic-boundaries.test.ts',budget=file==='explore-output-budget.test.ts';
const inventory=[['vitest',dynamic?['describe','it','expect','afterEach']:budget?['describe','it','expect','beforeAll','afterAll']:['describe','it','expect','beforeEach','afterEach']],['fs',['* as fs']],['path',['* as path']],['os',['* as os']],
 ...(budget?[['../src/mcp/tools',['getExploreOutputBudget','getExploreBudget','normalizeQuerySpelling','ToolHandler']],['../src/index',['default CodeGraph']]]:[['../src/index',['default CodeGraph']],['../src/mcp/tools',['ToolHandler']]]),
 ...(dynamic?[['../src/mcp/dynamic-boundaries',['scanDynamicDispatch']]]:[])];
const actual=sf.statements.filter(ts.isImportDeclaration).map(d=>{
 const c=d.importClause,b=c?.namedBindings;
 if(!ts.isStringLiteral(d.moduleSpecifier)||!c||c.isTypeOnly)throw Error('unsupported public import');
 if(c.name){if(b)throw Error('mixed import');return [d.moduleSpecifier.text,['default '+c.name.text]]}
 if(!b)throw Error('missing import binding');
 return [d.moduleSpecifier.text,ts.isNamespaceImport(b)?['* as '+b.name.text]:[...b.elements].map(e=>{
  if(e.propertyName||e.isTypeOnly)throw Error('aliased import');return e.name.text;
 })];
});
if(JSON.stringify(actual)!==JSON.stringify(inventory))throw Error('changed public imports');
const allowed=new Map([['expect','vitest'],['fs','fs'],['path','path'],['os','os'],['CodeGraph','../src/index'],['ToolHandler','../src/mcp/tools']]);
const line=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
const pos=n=>{const p=sf.getLineAndCharacterOfPosition(n.getStart(sf));return [p.line+1,p.character+1]};
const end=n=>{const p=sf.getLineAndCharacterOfPosition(n.getEnd());return [p.line+1,p.character+1]};
const inside=(d,b)=>d.getStart(sf)>=b.getStart(sf)&&d.end<=b.end;
const namespaceMethods={fs:new Set(['mkdtempSync','mkdirSync','writeFileSync','existsSync','rmSync']),path:new Set(['join']),os:new Set(['tmpdir']),CodeGraph:new Set(['initSync']),Array:new Set(['from']),Object:new Set(['entries'])};
const dataMethods=new Set(['join','map','split','match','push','trim','find','findIndex','startsWith','endsWith','toLowerCase',...(dynamic?['slice']:[]),...(budget?['includes','indexOf','test']:[])]);
const matcherMethods=new Set(['toMatch','toContain','toBe','toBeFalsy','toBeGreaterThanOrEqual','toBeLessThan']);
const wanted=new Set(lines),found=new Set(),rows=[];
function expectRoot(n){if(ts.isPropertyAccessExpression(n)&&n.name.text==='not')n=n.expression;return ts.isCallExpression(n)&&ts.isIdentifier(n.expression)&&n.expression.text==='expect'}
function declaration(id){const ds=checker.getSymbolAtLocation(id)?.declarations;if(!ds||ds.length!==1)throw Error('unbound public declaration: '+id.text);return ds[0]}
function importBinding(id,expected){
 let d=declaration(id);while(d&&!ts.isImportDeclaration(d))d=d.parent;
 if(!d||d.moduleSpecifier.text!==expected)throw Error('shadowed public import: '+id.text);
}
function site(n){
 const l=line(n),body=n.arguments[1];
 const plan=dynamic&&l>=365?[basePlan[0],basePlan[1],[330],['314:testDir','315:cg','316:handler'],['318:setup','338:nodeFamily'],[327],[322]]:basePlan;
 const constants=dynamic&&l>=365?new Set(['345:engine','356:registry']):new Set();
 if(found.has(l)||!ts.isStringLiteral(n.arguments[0])||!body||!ts.isArrowFunction(body))throw Error('wrong public body');
 found.add(l);
 const hooks=[];
 for(let p=n.parent;p;p=p.parent){
  if(!ts.isBlock(p)||!ts.isCallExpression(p.parent?.parent)||p.parent.parent.expression.getText(sf)!=='describe')continue;
  for(const statement of p.statements){
   if(!ts.isExpressionStatement(statement)||!ts.isCallExpression(statement.expression))continue;
   const call=statement.expression,name=call.expression.getText(sf);
   if(!(budget?['beforeAll','afterAll']:['beforeEach','afterEach']).includes(name))continue;
   if(call.arguments.length!==1||!ts.isArrowFunction(call.arguments[0]))throw Error('unreviewed hook');
   hooks.push(call.arguments[0]);
  }
 }
 if(JSON.stringify(hooks.map(h=>line(h.parent)).sort((a,b)=>a-b))!==JSON.stringify(plan[2]))throw Error('changed public hook closure');
 const roots=[body,...hooks],helpers=new Map(),seen=new Set(),imports=new Set(),outer=new Set(),methods=new Set(),assertions=[],helperAssertions=[],constantRoots=new Set();
 function helper(id){
  const d=declaration(id),key=line(d)+':'+id.text;
  if(!plan[4].includes(key))throw Error('unreviewed helper '+key);
  let fn;
  if(ts.isFunctionDeclaration(d))fn=d;
  else if(ts.isVariableDeclaration(d)&&ts.isArrowFunction(d.initializer))fn=d.initializer;
  else throw Error('unreviewed helper shape');
  if(!helpers.has(key)){helpers.set(key,fn);roots.push(fn);audit(fn)}
 }
 function audit(x){
  if(seen.has(x))return;seen.add(x);
  if(ts.isTypeNode(x))return;
  if(ts.isNewExpression(x)){
   if(x.expression.getText(sf)!=='ToolHandler'||!plan[5].includes(line(x))||x.arguments?.length!==1||x.arguments[0].getText(sf)!=='cg')throw Error('unreviewed constructor');
   importBinding(x.expression,'../src/mcp/tools');
  }
  if(ts.isForStatement(x)||ts.isForOfStatement(x)){if(!plan[6].includes(line(x)))throw Error('unreviewed loop')}
  if(ts.isWhileStatement(x)||ts.isDoStatement(x)||ts.isForInStatement(x))throw Error('unreviewed repetition');
  if(ts.isElementAccessExpression(x)){
   if(!['res.content[0]','m[1]','files[0]','sourced[0]',...(budget?['result.content?.[0]']:[])].includes(x.getText(sf)))throw Error('unreviewed element access '+x.getText(sf));
  }
  if(ts.isCallExpression(x)){
   const e=x.expression;
   if(ts.isIdentifier(e)){
    if(e.text==='expect'){
     importBinding(e,'vitest');
     if(inside(x,body))assertions.push(line(x));
     else if(file==='explore-nl-stopword-collision.test.ts'&&line(x)===105)helperAssertions.push(x);
     else throw Error('unexpected assertion outside body');
    }else helper(e);
   }else if(ts.isPropertyAccessExpression(e)){
    const owner=e.expression.getText(sf),name=e.name.text;
    if(Object.hasOwn(namespaceMethods,owner)){
     if(!namespaceMethods[owner].has(name))throw Error('unreviewed namespace method');
     if(owner==='Object'){if(!dynamic||e.getText(sf)!=='Object.entries'||x.arguments.length!==1||x.arguments[0].getText(sf)!=='files')throw Error('unreviewed Object use')}
     else if(owner!=='Array')importBinding(e.expression,allowed.get(owner));
    }else if(['cg','h','handler'].includes(owner)){
     const d=declaration(e.expression),key=line(d)+':'+owner;
     if(!plan[3].includes(key)||!(owner==='cg'?['indexAll','close','destroy'].includes(name):name==='execute'))throw Error('unreviewed graph/handler method');
     if(name==='execute'&&(!ts.isStringLiteral(x.arguments[0])||x.arguments[0].text!==(file==='node-file-view.test.ts'?'spannercg_node':'spannercg_explore')||x.arguments.length!==2))throw Error('unreviewed public MCP call');
    }else if(expectRoot(e.expression)){
     if(!matcherMethods.has(name))throw Error('unreviewed matcher');
    }else if(!dataMethods.has(name)||name==='test'&&!(budget&&e.expression.kind===ts.SyntaxKind.RegularExpressionLiteral))throw Error('unreviewed data method '+name);
    methods.add(owner+'.'+name);
   }else throw Error('unreviewed dynamic call');
  }
  if(ts.isIdentifier(x)){
   if(ts.isPropertyAccessExpression(x.parent)&&x.parent.name===x)return;
   if(ts.isPropertyAssignment(x.parent)&&x.parent.name===x&&!ts.isComputedPropertyName(x.parent.name))return;
   const symbol=checker.getSymbolAtLocation(x);
   if(!symbol){
    if(x.text==='process'){
     const env=x.parent,flag=env.parent,op=flag.parent;
     if(!budget||!ts.isPropertyAccessExpression(env)||env.expression!==x||env.name.text!=='env'||!ts.isPropertyAccessExpression(flag)||flag.name.text!=='SPANNERCG_EXPLORE_LINENUMS'||!((line(x)===223||line(x)===239)&&ts.isDeleteExpression(op)&&op.expression===flag||line(x)===231&&ts.isBinaryExpression(op)&&op.left===flag&&op.operatorToken.kind===ts.SyntaxKind.EqualsToken&&ts.isStringLiteral(op.right)&&op.right.text==='0'))throw Error('unreviewed original environment operation');
    }else if(x.text!=='Array'&&!(dynamic&&x.text==='Object'))throw Error('unresolved identifier '+x.text)
   }
   else for(const d of symbol.declarations??[]){
    if(ts.isImportSpecifier(d)||ts.isNamespaceImport(d)||ts.isImportClause(d)){
     if(allowed.get(x.text)===undefined)throw Error('unreviewed imported closure');
     importBinding(x,allowed.get(x.text));imports.add(x.text);
    }else if(d.getSourceFile()===sf&&!roots.some(b=>inside(d,b))){
     const k=line(d)+':'+x.text;
     if(plan[4].includes(k)){helper(x)}
     else if(ts.isVariableDeclaration(d)&&!d.initializer&&plan[3].includes(k))outer.add(k);
     else if(ts.isVariableDeclaration(d)&&d.initializer&&constants.has(k)&&d.parent.flags&ts.NodeFlags.Const){if(!constantRoots.has(k)){constantRoots.add(k);outer.add(k);roots.push(d.initializer);audit(d.initializer)}}
     else throw Error('unreviewed outer binding '+k);
    }
   }
  }
  ts.forEachChild(x,audit);
 }
 for(const r of roots)audit(r);
 if(!imports.has('expect')||!imports.has('CodeGraph')||!imports.has('ToolHandler')||!assertions.length||helperAssertions.length!==Number(file==='explore-nl-stopword-collision.test.ts'))throw Error('incomplete public assertion closure');
 const helperMatchers=helperAssertions.map(x=>{
  const e=x.parent?.expression===x&&ts.isPropertyAccessExpression(x.parent)?x.parent:null;
  if(!e||!ts.isCallExpression(e.parent)||e.parent.expression!==e||e.name.text!=='toBeFalsy')throw Error('wrong helper matcher');
  return {name:e.name.text,matcher_start:pos(e.name),matcher_end:end(e.name),expression_start:pos(e.parent),expression_end:end(e.parent)};
 });
 rows.push({line:l,expect_lines:assertions,helper_matchers:helperMatchers,hooks:plan[2],imports:[...imports].sort(),outer:[...outer].sort(),helpers:[...helpers.keys()].sort(),methods:[...methods].sort()});
}
function visit(n){if(ts.isCallExpression(n)&&wanted.has(line(n))&&n.expression.getText(sf)==='it')site(n);ts.forEachChild(n,visit)}
visit(sf);
if(found.size!==wanted.size)throw Error('missing public declaration');
process.stdout.write(JSON.stringify({imports:inventory,rows:rows.sort((a,b)=>a.line-b.line)}));
