'use strict';
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const drupal=file==='drupal.test.ts';
const native=file==='fabric-view.test.ts'||file==='expo-modules.test.ts';
const ids=file==='bounded-framework-ids.test.ts';
const nestLines=[445,456,468],nest=file==='frameworks.test.ts'&&lines.some(l=>nestLines.includes(l));
if(nest&&(require('node:crypto').createHash('sha256').update(source).digest('hex')!=='2b6550c7537f3d3f763bef460f6a925ac81836d64eda3796c4815cea8cec4c2a'||
    JSON.stringify(lines)!==JSON.stringify(nestLines)))throw Error('wrong exact Nest source selection');
const exact={
 'fabric-view.test.ts':['7b130f5b13129d22c29c33d90df668791bcf52db594d1aa7fb9e8a83ce8a4101',[17,42,48]],
 'expo-modules.test.ts':['f085c184e41741fd451eebea660bf10b4cf8fe6e98072aa85176d4245b1a4666',[17,53,66,76]],
 'bounded-framework-ids.test.ts':['2949262bdc9efd5ed70d2402ade5f627e28272ecb6da135ad2d275702ff33f88',[25,37,45]],
};
if(!drupal&&!native&&!ids&&file!=='frameworks.test.ts')throw Error('unexpected route source');
if(native||ids){
 const [sha,selected]=exact[file];
 if(require('node:crypto').createHash('sha256').update(source).digest('hex')!==sha||JSON.stringify(lines)!==JSON.stringify(selected))
   throw Error('wrong exact native syntax/identity source selection');
}
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('unparseable route source');
const opts={noLib:true,noResolve:true};
const host=ts.createCompilerHost(opts);host.getSourceFile=f=>f===file?sf:undefined;host.fileExists=f=>f===file;host.readFile=f=>f===file?source:undefined;
const checker=ts.createProgram([file],opts,host).getTypeChecker();
const prefix='../src/resolution/frameworks/';
const inventory=native?[
  ['vitest',['describe','it','expect','beforeEach','afterEach'],false],
  ['node:fs',['* as fs'],false],['node:path',['* as path'],false],['node:os',['* as os'],false],
  ['../src',['CodeGraph'],false],
  [prefix+(file==='fabric-view.test.ts'?'fabric':'expo-modules'),[file==='fabric-view.test.ts'?'fabricViewResolver':'expoModulesResolver'],false],
]:ids?[
  ['vitest',['describe','it','expect'],false],
  ['../src/extraction/tree-sitter-helpers',['boundedSyntheticId'],false],
  [prefix+'express',['expressResolver'],false],
]:drupal?[
  ['fs',['* as fs'],false],['os',['* as os'],false],['path',['* as path'],false],['vitest',['afterEach','beforeAll','describe','expect','it'],false],['../src',['CodeGraph'],false],['../src/extraction/grammars',['initGrammars','loadAllGrammars'],false],[prefix+'drupal',['drupalResolver'],false],['../src/resolution/types',['ResolutionContext'],true]
]:[
  ['vitest',['describe','it','expect'],false],['../src/resolution/types',['FrameworkResolver','UnresolvedRef'],true],['../src/types',['Node'],true],['../src/resolution/frameworks',['getApplicableFrameworks'],false],['../src/resolution/types',['FrameworkResolver'],true],
  [prefix+'python',['djangoResolver'],false],[prefix+'python',['flaskResolver','fastapiResolver'],false],[prefix+'express',['expressResolver'],false],[prefix+'nestjs',['nestjsResolver'],false],[prefix+'laravel',['laravelResolver'],false],[prefix+'ruby',['railsResolver'],false],[prefix+'java',['springResolver'],false],[prefix+'play',['playResolver'],false],['../src/extraction/grammars',['isSourceFile','isPlayRoutesFile'],false],[prefix+'go',['goResolver'],false],[prefix+'goframe',['goframeResolver'],false],[prefix+'rust',['rustResolver'],false],[prefix+'csharp',['aspnetResolver'],false],[prefix+'swift',['vaporResolver'],false],[prefix+'react',['reactResolver'],false],[prefix+'svelte',['svelteResolver'],false],[prefix+'astro',['astroResolver'],false]
];
const actual=sf.statements.filter(ts.isImportDeclaration).map(d=>{
  const c=d.importClause,b=c?.namedBindings;
  if(!ts.isStringLiteral(d.moduleSpecifier)||!c||c.name||!b)throw Error('unsupported route import');
  const names=ts.isNamespaceImport(b)?['* as '+b.name.text]:[...b.elements].map(e=>{if(e.propertyName||e.isTypeOnly)throw Error('unexpected route import alias');return e.name.text;});
  return [d.moduleSpecifier.text,names,c.isTypeOnly];
});
if(JSON.stringify(actual)!==JSON.stringify(inventory))throw Error('changed route import inventory');
const resolvers=new Map(inventory.filter(([p])=>p.startsWith(prefix)).flatMap(([p,ns])=>ns.map(n=>[n,p])));
const allowed=new Map([...resolvers,['expect','vitest'],...(['initGrammars','loadAllGrammars','isSourceFile','isPlayRoutesFile'].map(n=>[n,'../src/extraction/grammars']))]);
if(ids)allowed.set('boundedSyntheticId','../src/extraction/tree-sitter-helpers');
const outerHelpers=new Set(native||ids?[]:drupal?['29:makeContext','151:routing']:nest?['433:baseContext']:['1544:routeNames']);
const wanted=new Set(lines),found=new Set(),rows=[];
if(wanted.size!==lines.length)throw Error('duplicate route declaration');
const line=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
const inside=(d,b)=>d.getStart(sf)>=b.getStart(sf)&&d.end<=b.end;
function site(n){
  const l=line(n),body=n.arguments[1];
  if(found.has(l)||!ts.isStringLiteralLike(n.arguments[0])||!body||(!ts.isArrowFunction(body)&&!ts.isFunctionExpression(body)))throw Error('wrong route body');
  found.add(l);
  if(nest){
    // The pinned describe has one literal base object and three callbacks.
    // Certify only the reviewed spread and callback inventory, not arbitrary
    // context implementations, graph methods, I/O or runtime providers.
    const scope=n.parent?.parent;
    if(!ts.isBlock(scope)||!ts.isArrowFunction(scope.parent)||!ts.isCallExpression(scope.parent.parent)||
       scope.parent.parent.expression.getText(sf)!=='describe'||
       scope.parent.parent.arguments[0].getText(sf)!=="'nestjsResolver.detect'"||scope.statements.length!==4)
      throw Error('unapproved Nest context scope');
    const base=scope.statements[0];
    if(!ts.isVariableStatement(base)||base.declarationList.declarations.length!==1)throw Error('wrong Nest base context');
    const d=base.declarationList.declarations[0],baseNames=['getNodesInFile','getNodesByName','getNodesByQualifiedName','getNodesByKind','fileExists','getProjectRoot','getAllFiles','getNodesByLowerName','getImportMappings'];
    if(d.name.getText(sf)!=='baseContext'||!ts.isObjectLiteralExpression(d.initializer)||
       JSON.stringify(d.initializer.properties.map(p=>p.name?.getText(sf)))!==JSON.stringify(baseNames)||
       d.initializer.properties.some(p=>!ts.isPropertyAssignment(p)||!ts.isArrowFunction(p.initializer)||p.initializer.parameters.length!==0||
          !['[]','false',"'/test'"].includes(p.initializer.body.getText(sf))))throw Error('wrong Nest base callbacks');
    const st=body.body.statements;
    if(!ts.isArrowFunction(body)||body.parameters.length!==0||!ts.isBlock(body.body)||st.length!==2||
       !ts.isVariableStatement(st[0])||st[0].declarationList.declarations.length!==1)throw Error('wrong Nest literal context body');
    const ctx=st[0].declarationList.declarations[0],p=ctx.initializer?.properties;
    const names=l===456?['getAllFiles','readFile']:['readFile'];
    if(ctx.name.getText(sf)!=='context'||!ts.isObjectLiteralExpression(ctx.initializer)||p.length!==names.length+1||
       !ts.isSpreadAssignment(p[0])||p[0].expression.getText(sf)!=='baseContext'||
       JSON.stringify(p.slice(1).map(x=>x.name?.getText(sf)))!==JSON.stringify(names)||
       p.slice(1).some(x=>!ts.isPropertyAssignment(x)||!ts.isArrowFunction(x.initializer)))throw Error('wrong Nest literal callback inventory');
    const read=p[p.length-1].initializer,cond=read.body;
    if(read.parameters.length!==1||read.parameters[0].name.getText(sf)!=='p'||!ts.isConditionalExpression(cond)||
       !ts.isBinaryExpression(cond.condition)||cond.condition.left.getText(sf)!=='p'||
       cond.condition.operatorToken.kind!==ts.SyntaxKind.EqualsEqualsEqualsToken||
       !ts.isStringLiteral(cond.condition.right)||cond.condition.right.text!==(l===456?'src/users.controller.ts':'package.json')||
       cond.whenFalse.kind!==ts.SyntaxKind.NullKeyword)throw Error('wrong Nest readFile literal condition');
    if(l===456){
      const files=p[1].initializer;
      if(files.parameters.length!==0||!ts.isArrayLiteralExpression(files.body)||
         files.body.elements.length!==1||!ts.isStringLiteral(files.body.elements[0])||
         files.body.elements[0].text!==cond.condition.right.text||
         !ts.isNoSubstitutionTemplateLiteral(cond.whenTrue))throw Error('wrong Nest source literal');
    }else if(!ts.isCallExpression(cond.whenTrue)||cond.whenTrue.expression.getText(sf)!=='JSON.stringify'||
       cond.whenTrue.arguments.length!==1||!ts.isObjectLiteralExpression(cond.whenTrue.arguments[0]))throw Error('wrong Nest manifest literal');
  }
  const roots=[body],seen=new Set(),imports=new Set(),outer=new Set(),methods=new Set(),unresolved=new Set(),hooks=[];
  if(native||ids){
    // Selected syntax describes have no active lifecycle hooks. Unrelated
    // sibling E2E describes keep their source untouched and are not executed.
    const scopes=[sf];
    for(let p=n.parent;p;p=p.parent){
      if(ts.isBlock(p)&&ts.isArrowFunction(p.parent)&&ts.isCallExpression(p.parent.parent)&&p.parent.parent.expression.getText(sf)==='describe')scopes.push(p);
    }
    for(const scope of scopes)for(const statement of scope.statements??[]){
      if(ts.isExpressionStatement(statement)&&ts.isCallExpression(statement.expression)&&['beforeAll','beforeEach','afterEach','afterAll'].includes(statement.expression.expression.getText(sf)))throw Error('unapproved native syntax hook '+l);
    }
  }
  if(drupal){
    const before=sf.statements.filter(ts.isExpressionStatement).map(s=>s.expression).filter(c=>ts.isCallExpression(c)&&c.expression.getText(sf)==='beforeAll');
    if(before.length!==1||line(before[0])!==543||before[0].arguments.length!==1||!ts.isArrowFunction(before[0].arguments[0]))throw Error('wrong Drupal global readiness');
    roots.push(before[0].arguments[0]);hooks.push(543);
  }
  function audit(x){
    if(seen.has(x))return;seen.add(x);
    if(ts.isTypeNode(x))return;
    if(ts.isNewExpression(x))throw Error('unexpected route constructor '+l);
    if(ts.isCallExpression(x)){
      let e=x.expression;
      while(ts.isNonNullExpression(e)||ts.isParenthesizedExpression(e))e=e.expression;
      if(e.kind===ts.SyntaxKind.ImportKeyword||ts.isElementAccessExpression(e)||ts.isIdentifier(e)&&['require','eval','Function'].includes(e.text))throw Error('unbridged dynamic route invocation '+l);
      if(ts.isPropertyAccessExpression(e)){
        const owner=e.expression.getText(sf),m=e.name.text;
        if(resolvers.has(owner)){
          if(!(m==='extract'||owner==='goframeResolver'&&m==='detect'&&l===989||nest&&owner==='nestjsResolver'&&m==='detect'&&x.arguments.length===1||owner==='drupalResolver'&&m==='detect'&&l<=124||owner==='drupalResolver'&&m==='claimsReference'&&[134,140].includes(l)))throw Error('unsupported source route API '+l+':'+owner+'.'+m);
          if((native||ids)&&(m!=='extract'||x.arguments.length!==2))throw Error('unbridged native syntax extract arity '+l);
          methods.add(owner+'.'+m);
        }
      }
    }
    if(ts.isIdentifier(x)){
      if(ts.isPropertyAccessExpression(x.parent)&&x.parent.name===x)return;
      if(ts.isPropertyAssignment(x.parent)&&x.parent.name===x&&!ts.isComputedPropertyName(x.parent.name))return;
      const symbol=checker.getSymbolAtLocation(x);
      if(!symbol){
        if(!['JSON','Object','undefined'].includes(x.text))throw Error('unresolved route identifier '+l+':'+x.text);
        unresolved.add(x.text);
      }else for(const d of symbol.declarations??[]){
        if(ts.isImportSpecifier(d)||ts.isNamespaceImport(d)||ts.isImportClause(d)){
          let imp=d;while(imp&&!ts.isImportDeclaration(imp))imp=imp.parent;
          if(!imp||allowed.get(x.text)!==imp.moduleSpecifier.text)throw Error('unbridged route import '+l+':'+x.text);
          if(resolvers.has(x.text)){
            let member=x.parent;
            if(!ts.isPropertyAccessExpression(member)||member.expression!==x)throw Error('unbridged route resolver value '+l+':'+x.text);
            while(ts.isNonNullExpression(member.parent)||ts.isParenthesizedExpression(member.parent))member=member.parent;
            if(!ts.isCallExpression(member.parent)||member.parent.expression!==member)throw Error('unbridged route resolver value '+l+':'+x.text);
          }
          if(ids&&x.text==='boundedSyntheticId'){
            if(!ts.isCallExpression(x.parent)||x.parent.expression!==x||x.parent.arguments.length!==5)
              throw Error('unbridged bounded identity value/arity '+l);
            methods.add('boundedSyntheticId');
          }
          imports.add(x.text);
        }else if(d.getSourceFile()===sf&&!roots.some(b=>inside(d,b))){
          if(ts.isFunctionDeclaration(d)&&d.body||ts.isVariableDeclaration(d)&&d.initializer){
            const key=line(d)+':'+d.name?.getText(sf);
            if(!outerHelpers.has(key))throw Error('unreviewed route helper '+l+':'+key);
            outer.add(key);roots.push(d);audit(ts.isFunctionDeclaration(d)?d.body:d.initializer);
          }else if(ts.isParameter(d)||ts.isBindingElement(d))throw Error('unreviewed route lexical binding '+l+':'+x.text);
        }
      }
    }
    ts.forEachChild(x,audit);
  }
  for(const r of [...roots])audit(r);
  if(!imports.has('expect')||![...imports].some(i=>resolvers.has(i)||['isSourceFile','isPlayRoutesFile','boundedSyntheticId'].includes(i)))throw Error('no source route API observation');
  rows.push({line:l,imports:[...imports].sort(),outer:[...outer].sort(),methods:[...methods].sort(),unresolved:[...unresolved].sort(),hooks});
}
function visit(n){if(ts.isCallExpression(n)&&wanted.has(line(n))&&n.expression.getText(sf)==='it')site(n);ts.forEachChild(n,visit);}
visit(sf);
if(found.size!==wanted.size)throw Error('missing route audit declaration');
rows.sort((a,b)=>a.line-b.line);
process.stdout.write(JSON.stringify({imports:inventory,rows}));
