'use strict';
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const contract=JSON.parse(fs.readFileSync(path.join(__dirname,'synthesis_archive_contract.json'),'utf8'));
const expected=Object.hasOwn(contract.files,file)?contract.files[file]:null;
const eq=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
const need=(v,m)=>{if(!v)throw Error(m)};
const digest=s=>crypto.createHash('sha256').update(s).digest('hex');
need(expected&&digest(source)===expected.source&&eq(lines,expected.lines),'wrong synthesis source/selection');
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
need(!sf.parseDiagnostics.length,'unparseable synthesis source');
const opts={noLib:true,noResolve:true},host=ts.createCompilerHost(opts);
host.getSourceFile=f=>f===file?sf:undefined;host.fileExists=f=>f===file;host.readFile=f=>f===file?source:undefined;
const checker=ts.createProgram([file],opts,host).getTypeChecker();
const line=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
const inventory=sf.statements.filter(ts.isImportDeclaration).map(d=>{
 const c=d.importClause,b=c?.namedBindings;
 need(ts.isStringLiteral(d.moduleSpecifier)&&c&&!c.name&&b,'unsupported synthesis import');
 return [d.moduleSpecifier.text,ts.isNamespaceImport(b)?['* as '+b.name.text]:[...b.elements].map(e=>{
    need(!e.propertyName&&!e.isTypeOnly,'aliased synthesis import');return e.name.text;
 }),c.isTypeOnly];
});
need(eq(inventory,expected.inventory),'changed synthesis imports');
// Top-level initialization must be only the pinned declarations, describes and grammar bootstrap.
const top=sf.statements.filter(n=>!ts.isImportDeclaration(n)).map(n=>{
 need(ts.isFunctionDeclaration(n)||ts.isExpressionStatement(n)&&ts.isCallExpression(n.expression)&&['describe','beforeAll'].includes(n.expression.expression.getText(sf)),'unbridged top-level synthesis execution');
 return [line(n),ts.SyntaxKind[n.kind]];
});
need(eq(top,expected.top),'changed top-level synthesis inventory');
const allowed=new Map([['expect',['vitest']],['CodeGraph',['../src']],['fs',['fs','node:fs']],['path',['path','node:path']],['os',['os','node:os']],['initGrammars',['../src/extraction/grammars']],['loadAllGrammars',['../src/extraction/grammars']]]);
const namespace={fs:new Set(['writeFileSync','mkdirSync','mkdtempSync','rmSync']),path:new Set(['join','dirname','basename']),os:new Set(['tmpdir']),CodeGraph:new Set(['init','initSync']),JSON:new Set(['stringify'])};
const graphMethods=new Set(['indexAll','close','destroy','getNodesByKind','getIncomingEdges','getOutgoingEdges','getCallers']);
// Existing methods, admitted only in these exact new file contracts.
if(file==='ts-field-classification.test.ts'){
 graphMethods.add('getNodesByName');graphMethods.add('getNode');namespace.Promise=new Set(['all']);
}
if(file==='goframe.test.ts')namespace.Object=new Set(['fromEntries']);
const found=new Set(),rows=[],callsSeen=new Set(),sqlSeen=new Set(),helpersSeen={};
function literal(n){
 if(ts.isStringLiteralLike(n))return n.text;
 if(ts.isBinaryExpression(n)&&n.operatorToken.kind===ts.SyntaxKind.PlusToken)return literal(n.left)+literal(n.right);
 throw Error('unapproved computed synthesis SQL');
}
function site(n){
 const l=line(n),body=n.arguments[1],ancestors=[sf];
 need(!found.has(l)&&ts.isStringLiteralLike(n.arguments[0])&&body&&(ts.isArrowFunction(body)||ts.isFunctionExpression(body)),'unsupported synthesis test');
 found.add(l);
 for(let p=n.parent;p;p=p.parent)if(ts.isBlock(p)&&ts.isCallExpression(p.parent?.parent)&&p.parent.parent.expression.getText(sf)==='describe')ancestors.push(p);
 const scopes=[];
 for(const scope of ancestors)for(const statement of scope.statements??[]){
   if(!ts.isExpressionStatement(statement)||!ts.isCallExpression(statement.expression))continue;
   const call=statement.expression,name=call.expression.getText(sf);
   if(!['beforeAll','beforeEach','afterEach'].includes(name))continue;
   need(call.arguments.length===1&&ts.isArrowFunction(call.arguments[0]),'unsupported synthesis hook');
   scopes.push(call.arguments[0]);
 }
 const seen=new Set(),imports=new Set(),outer=new Set(),unresolved=new Set(),calls=new Set(),roots=[body,...scopes];
 const inside=(d,b)=>d.getStart(sf)>=b.getStart(sf)&&d.end<=b.end;
 function audit(x){
   if(seen.has(x))return;seen.add(x);if(ts.isTypeNode(x))return;
   if(ts.isNewExpression(x)){
     need(ts.isIdentifier(x.expression)&&x.expression.text==='Set'&&!checker.getSymbolAtLocation(x.expression)&&x.arguments?.length===1,'unsupported constructor');
     calls.add('NEW '+x.expression.getText(sf));
   }
   if(ts.isCallExpression(x)){
     const e=x.expression;
     need(e.kind!==ts.SyntaxKind.ImportKeyword&&!ts.isElementAccessExpression(e)&&!(ts.isIdentifier(e)&&['require','eval','Function'].includes(e.text)),'unbridged dynamic synthesis invocation');
     if(ts.isPropertyAccessExpression(e)){
       const owner=e.expression.getText(sf),name=e.name.text;calls.add(owner+'.'+name);
       if(Object.hasOwn(namespace,owner))need(namespace[owner].has(name),'unsupported namespace method '+owner+'.'+name);
       if(owner==='cg')need(graphMethods.has(name),'unsupported graph method '+name);
       if(name==='prepare'){
         need(owner==='db'&&x.arguments.length===1,'unsupported synthesis prepare');
         const sql=literal(x.arguments[0]).trim().replace(/\s+/g,' ');
         const rule=Object.hasOwn(contract.sql,sql)?contract.sql[sql]:null,access=x.parent,invoke=access.parent;
         need(expected.sqls.includes(sql)&&rule&&ts.isPropertyAccessExpression(access)&&access.expression===x&&ts.isCallExpression(invoke)&&invoke.expression===access&&rule.modes.includes(access.name.text),'unsupported synthesis SQL method');
         need(rule.params.length?invoke.arguments.length===1&&ts.isIdentifier(invoke.arguments[0])&&invoke.arguments[0].text==='name':invoke.arguments.length===0,'unsupported synthesis SQL args');
         sqlSeen.add(sql);
       }else if(['all','get'].includes(name)&&!(file==='ts-field-classification.test.ts'&&owner==='Promise'&&name==='all')){
         need(ts.isCallExpression(e.expression)&&ts.isPropertyAccessExpression(e.expression.expression)&&e.expression.expression.name.text==='prepare','unsupported synthesis bound query');
       }
     }else if(ts.isIdentifier(e))calls.add(e.text);
     else throw Error('unsupported synthesis callee');
   }
   if(ts.isIdentifier(x)){
     if(ts.isPropertyAccessExpression(x.parent)&&x.parent.name===x)return;
     if(ts.isPropertyAssignment(x.parent)&&x.parent.name===x&&!ts.isComputedPropertyName(x.parent.name))return;
     const symbol=checker.getSymbolAtLocation(x);
     if(!symbol){need(['Set','JSON'].includes(x.text)||file==='ts-field-classification.test.ts'&&x.text==='Promise'||file==='goframe.test.ts'&&x.text==='Object','unresolved synthesis identifier '+x.text);unresolved.add(x.text);}
     else for(const d of symbol.declarations??[]){
       if(ts.isImportSpecifier(d)||ts.isNamespaceImport(d)||ts.isImportClause(d)){
         let imp=d;while(imp&&!ts.isImportDeclaration(imp))imp=imp.parent;
         need(imp&&allowed.get(x.text)?.includes(imp.moduleSpecifier.text),'unbridged source binding '+x.text);
         imports.add(x.text+':'+imp.moduleSpecifier.text);
       }else if(d.getSourceFile()===sf&&!roots.some(b=>inside(d,b))){
         const key=line(d)+':'+d.name?.getText(sf),kind=ts.SyntaxKind[d.kind];
         need(Object.hasOwn(expected.helpers,key)&&expected.helpers[key]===kind,'unreviewed helper '+key);
         outer.add(key);helpersSeen[key]=kind;
         if(ts.isFunctionDeclaration(d)&&d.body){roots.push(d);audit(d.body);}
         else if(ts.isVariableDeclaration(d)&&d.initializer){need(ts.isArrowFunction(d.initializer),'unreviewed helper initializer');roots.push(d);audit(d.initializer);}
         else need(ts.isVariableDeclaration(d)&&!d.initializer,'unsupported external binding');
       }
     }
   }ts.forEachChild(x,audit);
 }
 for(const r of [...roots])audit(r);
 need(imports.has('expect:vitest')&&imports.has('CodeGraph:../src'),'no selected graph observation');
 for(const c of calls)callsSeen.add(c);
 rows.push({line:l,imports:[...imports].sort(),outer:[...outer].sort(),unresolved:[...unresolved].sort(),hooks:scopes.map(line).sort((a,b)=>a-b)});
}
function visit(n){if(ts.isCallExpression(n)&&lines.includes(line(n))&&n.expression.getText(sf)==='it')site(n);ts.forEachChild(n,visit);}
visit(sf);
need(found.size===lines.length&&eq(rows,expected.rows)&&eq(Object.entries(helpersSeen).sort(),Object.entries(expected.helpers).sort()),'changed synthesis lexical closure');
need(digest(JSON.stringify([...callsSeen].sort()))===expected.callsDigest&&eq([...sqlSeen].sort(),expected.sqls),'changed synthesis operation inventory');
process.stdout.write(JSON.stringify({imports:inventory,rows,callsDigest:expected.callsDigest,sqls:[...sqlSeen].sort()}));
