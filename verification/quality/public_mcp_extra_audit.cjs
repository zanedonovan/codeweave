// Source closure audit for the two exact pinned public archive profiles.
// This is not a general acceptance rule for computed describe, loops or private APIs.
'use strict';
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const plans={
 'symbol-lookup.test.ts':{
  sha:'2cd56c2af2a64eb90111b69f2e7fc121946abbb62ad6d10d00b5b4374fb91fbd',
  sites:[109,117,126,133,139,145,152,161,166,211,218],counts:[3,2,3,2,2,2,3,1,2,3,4],
  imports:[['vitest',['describe','it','expect','beforeAll','beforeEach','afterEach']],['fs',['* as fs']],['path',['* as path']],['os',['* as os']],['../src/extraction/grammars',['initGrammars','loadAllGrammars']]],
  hooks:[29,90,103,186,205]},
 'adaptive-explore-sizing.test.ts':{
  sha:'8b7683cb004e4bc296e70e188f4e8097d5ca7db5067891fdbe110b430c191438',
  sites:[291,312,323,333,354,372,390],counts:[5,3,3,3,6,4,2],
  imports:[['vitest',['describe','it','expect','beforeAll','afterAll','beforeEach']],['fs',['* as fs']],['path',['* as path']],['os',['* as os']],['../src/mcp/tools',['ToolHandler']],['../src/index',['default CodeGraph']]],
  hooks:[75,260,267]}
};
const plan=plans[file],lookup=file==='symbol-lookup.test.ts';
const need=(ok,msg)=>{if(!ok)throw Error(msg)};
const equal=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
need(plan&&crypto.createHash('sha256').update(source).digest('hex')===plan.sha&&equal(lines,plan.sites),'wrong extra original pin');
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
need(!sf.parseDiagnostics.length,'unparseable extra original');
const options={noLib:true,noResolve:true},host=ts.createCompilerHost(options);
host.getSourceFile=f=>f===file?sf:undefined;host.fileExists=f=>f===file;host.readFile=f=>f===file?source:undefined;
const checker=ts.createProgram([file],options,host).getTypeChecker();
const line=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
const imp=sf.statements.filter(ts.isImportDeclaration).map(d=>{
 const c=d.importClause,b=c?.namedBindings;
 need(ts.isStringLiteral(d.moduleSpecifier)&&c&&!c.isTypeOnly,'unreviewed import');
 if(c.name){need(!b,'mixed import');return [d.moduleSpecifier.text,['default '+c.name.text]]}
 need(b,'missing import binding');
 return [d.moduleSpecifier.text,ts.isNamespaceImport(b)?['* as '+b.name.text]:[...b.elements].map(e=>{need(!e.propertyName&&!e.isTypeOnly,'aliased import');return e.name.text})];
});
need(equal(imp,plan.imports),'changed extra imports');
function bind(id,module){
 const ds=checker.getSymbolAtLocation(id)?.declarations;
 need(ds?.length===1,'unbound '+id.getText(sf));
 let d=ds[0];while(d&&!ts.isImportDeclaration(d))d=d.parent;
 need(d?.moduleSpecifier.text===module,'shadowed import');
}
const sites=[],hooks=[],env=[],guards=[],dynamic=[],config=[],binding=[],setup=[];
function visit(n){
 if(ts.isCallExpression(n)){
  const e=n.expression.getText(sf);
  if(['beforeAll','beforeEach','afterEach','afterAll'].includes(e)){
   bind(n.expression,'vitest');need(n.arguments.length===1&&ts.isArrowFunction(n.arguments[0]),'wrong hook');hooks.push(line(n));
  }
  if(e==='describe.skipIf(!HAS_SQLITE)'){
   need(lookup&&ts.isStringLiteral(n.arguments[0])&&ts.isArrowFunction(n.arguments[1]),'wrong SQLite guard');guards.push(line(n));
  }
  if(e==='require'){need(lookup&&n.arguments.length===1&&n.arguments[0].getText(sf)==="'node:sqlite'",'wrong SQLite runtime');setup.push(line(n))}
  if(e==='import'){need(lookup&&n.arguments.length===1&&ts.isStringLiteral(n.arguments[0]),'wrong dynamic import');dynamic.push(n.arguments[0].text)}
  if(e==='CodeGraph.initSync'){need(n.arguments.length===2&&ts.isObjectLiteralExpression(n.arguments[1]),'missing exact policy');config.push(n.arguments[1].getText(sf).replace(/\s/g,''))}
  if(e==='(handler as any).findSymbolMatches.bind'||e==='(handler as any).findAllSymbols.bind'){
   need(lookup&&n.arguments.length===1&&n.arguments[0].getText(sf)==='handler','wrong lookup binding');binding.push(e);
  }
  if(e==='it'&&plan.sites.includes(line(n))){
   bind(n.expression,'vitest');
   const [title,body]=n.arguments;
   need(ts.isStringLiteral(title)&&ts.isArrowFunction(body),'wrong original body');
   const assertions=[],calls=[];
   function bodyVisit(x){
    if(ts.isCallExpression(x)){
     const name=x.expression.getText(sf);
     if(name==='expect'){bind(x.expression,'vitest');assertions.push(line(x))}
     if(['findSymbolMatches','findAllSymbols','handler.execute'].includes(name)){
      const args=x.arguments.map(y=>y.getText(sf));
      if(name==='handler.execute')need(args.length===2&&args[0]===(lookup?"'spannercg_node'":"'spannercg_explore'"),'wrong original public invocation');
      else {need(lookup&&args.length===2&&args[0]==='cg'&&ts.isStringLiteral(x.arguments[1]),'wrong lookup invocation');
       const ds=checker.getSymbolAtLocation(x.expression)?.declarations;
       need(ds?.length===1&&ts.isVariableDeclaration(ds[0]),'wrong helper declaration');}
      calls.push({name,args});
     }
    }
    ts.forEachChild(x,bodyVisit);
   }
   bodyVisit(body);
   need(assertions.length===plan.counts[plan.sites.indexOf(line(n))]&&calls.length===1,'wrong assertion/invocation inventory');
   sites.push({line:line(n),expect_lines:assertions,calls,helper_matchers:[]});
  }
 }
 if(ts.isPropertyAccessExpression(n)&&n.getText(sf)==='process.env.SPANNERCG_ADAPTIVE_EXPLORE'){
  need(!lookup,'unexpected original flag');const p=n.parent;
  need(ts.isDeleteExpression(p)||ts.isBinaryExpression(p)&&p.left===n&&p.operatorToken.kind===ts.SyntaxKind.EqualsToken&&p.right.getText(sf)==="'0'",'unsupported flag access');
  env.push([line(n),p.getText(sf)]);
 }
 ts.forEachChild(n,visit);
}
visit(sf);
need(equal(sites.map(r=>r.line),lines),'wrong original sites');
need(equal(hooks,plan.hooks),'wrong original hooks '+JSON.stringify(hooks));
need(equal(config,lookup?["{config:{include:['**/*.rs'],exclude:[]},}","{config:{include:['src/**/*.ts'],exclude:[]},}"]:["{config:{include:['**/*.ts'],exclude:[]}}"]),'wrong original policy '+JSON.stringify(config));
need(lookup?equal(guards,[82,180])&&equal(setup,[36])&&equal(dynamic,['../src/index','../src/mcp/tools','../src/index','../src/mcp/tools'])&&equal(binding,['(handler as any).findSymbolMatches.bind','(handler as any).findAllSymbols.bind','(handler as any).findSymbolMatches.bind'])&&env.length===0:guards.length===0&&dynamic.length===0&&setup.length===0&&binding.length===0&&equal(env.map(v=>v[0]),[269,334,345]),'wrong original setup/flag closure '+JSON.stringify({guards,setup,dynamic,binding,env}));
process.stdout.write(JSON.stringify({imports:imp,rows:sites,hooks,config,guards,setup,dynamic,binding,env}));
