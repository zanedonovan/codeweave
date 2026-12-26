'use strict';
// Exact source-bound closure audit; never execute the original bodies.
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv.at(-1))]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const profiles={
 'scip-adapter.test.ts':{
  sha:'12595efeb3c86dac0f95cbd2c87058df18509feebd9a3019b729b38be7286368',
  lines:[154,160,165,170,176,188,195,218],
  imports:[['vitest',['describe','it','expect','beforeAll','afterEach']],['fs',['*fs']],['path',['*path']],['os',['*os']],['../src',['CodeGraph']],['../src/extraction/grammars',['initGrammars','loadAllGrammars']],['../src/extraction/scip-adapter',['loadScipDocuments','parseSymbolName','applyScipOverlay']]],
  allowed:['expect','fs','path','os','initGrammars','loadAllGrammars','loadScipDocuments','parseSymbolName'],
  outer:['33:varint','43:field','46:lenDelim','50:str','53:vint','58:occurrence','63:legacyOccurrence','67:relationship','70:symbolInfo','73:document','76:index','82:createTempDir','105:SYM','114:writeFixtureScip','146:cleanups'],
  hooks:[26,147],globals:['Math','Array','Buffer'],
  operations:['parseSymbolName','loadScipDocuments']
 },
 'symbol-parser.test.ts':{
  sha:'6e76477d4e04ebac3ebbfa7aa86f5853024d1c5eac2323ded12f88d53672f9ca',
  lines:[13,28,36,41,48,55],
  imports:[['vitest',['describe','it','expect']],['../src/registry/symbol-parser',['parseScipSymbol','symbolHash']]],
  allowed:['expect','parseScipSymbol','symbolHash'],outer:[],hooks:[],globals:[],
  operations:['parseScipSymbol','symbolHash']
 }
};
const p=profiles[file];
if(!p||crypto.createHash('sha256').update(source).digest('hex')!==p.sha||
    JSON.stringify(lines)!==JSON.stringify(p.lines))throw Error('wrong exact SCIP source/selection');
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('unparseable SCIP source');
const opts={noLib:true,noResolve:true},host=ts.createCompilerHost(opts);
host.getSourceFile=f=>f===file?sf:undefined;host.fileExists=f=>f===file;host.readFile=f=>f===file?source:undefined;
const checker=ts.createProgram([file],opts,host).getTypeChecker();
const inventory=sf.statements.filter(ts.isImportDeclaration).map(d=>{
 const c=d.importClause,b=c?.namedBindings;
 if(!ts.isStringLiteral(d.moduleSpecifier)||!c||c.name||c.isTypeOnly||!b)throw Error('unsupported SCIP import');
 const names=ts.isNamespaceImport(b)?['*'+b.name.text]:[...b.elements].map(e=>{
   if(e.propertyName||e.isTypeOnly)throw Error('aliased SCIP import');return e.name.text;
 });
 return [d.moduleSpecifier.text,names];
});
if(JSON.stringify(inventory)!==JSON.stringify(p.imports))throw Error('changed SCIP import inventory');
const line=x=>sf.getLineAndCharacterOfPosition(x.getStart(sf)).line+1;
const hooks=sf.statements.filter(ts.isExpressionStatement).map(s=>s.expression).filter(x=>ts.isCallExpression(x)&&['beforeAll','afterEach'].includes(x.expression.getText(sf)));
if(JSON.stringify(hooks.map(line))!==JSON.stringify(p.hooks))throw Error('changed SCIP hook inventory');
const roots=hooks.map(h=>{
 if(h.arguments.length!==1||!ts.isArrowFunction(h.arguments[0]))throw Error('unsupported SCIP hook');
 return h.arguments[0];
});
const rows=[],found=new Set();
function site(n) {
 const l=line(n),body=n.arguments[1];
 if(found.has(l)||!ts.isStringLiteralLike(n.arguments[0])||!body||!ts.isArrowFunction(body))throw Error('wrong SCIP original body');
 found.add(l);
 const closure=[body,...roots],seen=new Set(),outer=new Set(),used=new Set(),ops=new Set();
 const contains=(a,b)=>a.getStart(sf)>=b.getStart(sf)&&a.end<=b.end;
 function walk(x) {
  if(seen.has(x)||ts.isTypeNode(x))return;seen.add(x);
  if(ts.isCallExpression(x)&&(x.expression.kind===ts.SyntaxKind.ImportKeyword||
      ts.isElementAccessExpression(x.expression)||
      ts.isIdentifier(x.expression)&&['require','eval','Function'].includes(x.expression.text)))
    throw Error('unbridged dynamic SCIP call');
  if(ts.isIdentifier(x)){
   if(ts.isPropertyAccessExpression(x.parent)&&x.parent.name===x||
      ts.isPropertyAssignment(x.parent)&&x.parent.name===x)return;
   const symbol=checker.getSymbolAtLocation(x);
   if(!symbol){
    if(!p.globals.includes(x.text))throw Error('unresolved SCIP identifier '+x.text);
   }else for(const d of symbol.declarations??[]){
    if(ts.isImportSpecifier(d)||ts.isNamespaceImport(d)||ts.isImportClause(d)){
     if(!p.allowed.includes(x.text))throw Error('unbridged SCIP import '+x.text);
     used.add(x.text);
     if(p.operations.includes(x.text)){
      if(!ts.isCallExpression(x.parent)||x.parent.expression!==x||x.parent.arguments.length!==1)
        throw Error('unbridged SCIP API value or arity');
      ops.add(x.text);
     }
    }else if(d.getSourceFile()===sf&&!closure.some(r=>contains(d,r))){
     const key=line(d)+':'+d.name?.getText(sf);
     if(!p.outer.includes(key)||!(ts.isFunctionDeclaration(d)||ts.isVariableDeclaration(d)))
       throw Error('unreviewed outer SCIP declaration '+key);
     outer.add(key);closure.push(d);walk(d);
    }
   }
  }
  ts.forEachChild(x,walk);
 }
 for(const r of [...closure])walk(r);
 if(!used.has('expect')||!ops.size)throw Error('no SCIP body API observation');
 rows.push({line:l,imports:[...used].sort(),operations:[...ops].sort(),outer:[...outer].sort(),hooks:p.hooks});
}
function visit(n){if(ts.isCallExpression(n)&&n.expression.getText(sf)==='it'&&p.lines.includes(line(n)))site(n);ts.forEachChild(n,visit);}
visit(sf);
if(found.size!==p.lines.length)throw Error('missing SCIP declaration');
process.stdout.write(JSON.stringify({imports:inventory,rows:rows.sort((a,b)=>a.line-b.line)}));
