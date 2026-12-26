// Static lexical audit of the pinned context source and its actual hook closure.
'use strict';
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
if(file!=='context.test.ts')throw Error('wrong context source');
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('unparseable context source');
const opts={noLib:true,noResolve:true};
const host=ts.createCompilerHost(opts);host.getSourceFile=f=>f===file?sf:undefined;host.fileExists=f=>f===file;host.readFile=f=>f===file?source:undefined;
const checker=ts.createProgram([file],opts,host).getTypeChecker();
const inventory=[['vitest',['describe','it','expect','beforeEach','afterEach']],['fs',['* as fs']],['path',['* as path']],['os',['* as os']],['../src/index',['default CodeGraph']]];
const actual=sf.statements.filter(ts.isImportDeclaration).map(d=>{
    const c=d.importClause,b=c?.namedBindings;
    if(!ts.isStringLiteral(d.moduleSpecifier)||!c||c.isTypeOnly)throw Error('unsupported context import');
    if(c.name){if(b)throw Error('mixed context import');return [d.moduleSpecifier.text,['default '+c.name.text]];}
    if(!b)throw Error('missing context import binding');
    const names=ts.isNamespaceImport(b)?['* as '+b.name.text]:[...b.elements].map(e=>{
        if(e.propertyName||e.isTypeOnly)throw Error('aliased/type context import');return e.name.text;
    });
    return [d.moduleSpecifier.text,names];
});
if(JSON.stringify(actual)!==JSON.stringify(inventory))throw Error('changed context import inventory');
const allowed=new Map([['expect','vitest'],['fs','fs'],['path','path'],['os','os'],['CodeGraph','../src/index']]);
const graphMethods=new Set(['indexAll','destroy','getNodesByKind','getCode','findRelevantContext','buildContext']);
const namespaceMethods={fs:new Set(['mkdtempSync','mkdirSync','writeFileSync','existsSync','rmSync']),path:new Set(['join']),os:new Set(['tmpdir']),CodeGraph:new Set(['initSync']),Array:new Set(['from','isArray']),JSON:new Set(['parse'])};
const dataMethods=new Set(['find','values','map','some','toLowerCase','includes']);
const matcherMethods=new Set(['toBeDefined','toBeNull','toContain','toBeGreaterThan','toBe','toBeLessThanOrEqual','toMatch']);
const wanted=new Set(lines),found=new Set(),rows=[];
if(wanted.size!==lines.length)throw Error('duplicate context site');
const line=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
const inside=(d,b)=>d.getStart(sf)>=b.getStart(sf)&&d.end<=b.end;
function expectation(n){
    const e=ts.isPropertyAccessExpression(n)&&n.name.text==='not'?n.expression:n;
    return ts.isCallExpression(e)&&ts.isIdentifier(e.expression)&&e.expression.text==='expect';
}
function site(n){
    const l=line(n),body=n.arguments[1];
    if(found.has(l)||!ts.isStringLiteralLike(n.arguments[0])||!body||(!ts.isArrowFunction(body)&&!ts.isFunctionExpression(body)))throw Error('wrong context test shape');
    found.add(l);
    const scopes=[];
    for(let p=n.parent;p;p=p.parent){
        if(!ts.isBlock(p)||!ts.isCallExpression(p.parent?.parent)||p.parent.parent.expression.getText(sf)!=='describe')continue;
        for(const statement of p.statements){
            if(!ts.isExpressionStatement(statement)||!ts.isCallExpression(statement.expression))continue;
            const call=statement.expression,name=call.expression.getText(sf);
            if(!['beforeEach','afterEach'].includes(name))continue;
            if(call.arguments.length!==1||!ts.isArrowFunction(call.arguments[0]))throw Error('unsupported context hook');
            scopes.push(call.arguments[0]);
        }
    }
    if(JSON.stringify(scopes.map(line).sort((a,b)=>a-b))!=='[25,158]')throw Error('changed context hook closure');
    const roots=[body,...scopes],seen=new Set(),imports=new Set(),outer=new Set(),unresolved=new Set(),methods=new Set();
    function audit(x){
        if(seen.has(x))return;seen.add(x);
        if(ts.isTypeNode(x))return;
        if(ts.isNewExpression(x)||ts.isElementAccessExpression(x))throw Error('unbridged dynamic context operation '+l);
        if(ts.isCallExpression(x)){
            const e=x.expression;
            if(ts.isIdentifier(e)){
                if(e.text!=='expect')throw Error('unbridged direct context invocation '+l+':'+e.text);
            }else if(ts.isPropertyAccessExpression(e)){
                const owner=e.expression.getText(sf),name=e.name.text;
                if(Object.hasOwn(namespaceMethods,owner)){
                    if(!namespaceMethods[owner].has(name))throw Error('unbridged context namespace '+l+':'+owner+'.'+name);
                    methods.add(owner+'.'+name);
                }else if(owner==='cg'){
                    if(!graphMethods.has(name))throw Error('unbridged context graph API '+l+':'+name);
                    const decl=checker.getSymbolAtLocation(e.expression)?.declarations;
                    if(!decl||decl.length!==1||!ts.isVariableDeclaration(decl[0])||line(decl[0])!==23||decl[0].name.getText(sf)!=='cg')throw Error('shadowed context graph binding '+l);
                    methods.add('cg.'+name);
                }else if(expectation(e.expression)){
                    if(!matcherMethods.has(name))throw Error('unreviewed context matcher '+l+':'+name);
                    methods.add('expect.'+name);
                }else if(dataMethods.has(name)){
                    methods.add('data.'+name);
                }else throw Error('unbridged context invocation '+l+':'+name);
            }else throw Error('unbridged dynamic context invocation '+l);
        }
        if(ts.isIdentifier(x)){
            if(ts.isPropertyAccessExpression(x.parent)&&x.parent.name===x)return;
            if(ts.isPropertyAssignment(x.parent)&&x.parent.name===x&&!ts.isComputedPropertyName(x.parent.name))return;
            const symbol=checker.getSymbolAtLocation(x);
            if(!symbol){
                if(!['Array','JSON'].includes(x.text))throw Error('unresolved context identifier '+l+':'+x.text);
                unresolved.add(x.text);
            }else for(const d of symbol.declarations??[]){
                if(ts.isImportSpecifier(d)||ts.isNamespaceImport(d)||ts.isImportClause(d)){
                    let imp=d;while(imp&&!ts.isImportDeclaration(imp))imp=imp.parent;
                    if(!imp||allowed.get(x.text)!==imp.moduleSpecifier.text)throw Error('unbridged context import '+l+':'+x.text);
                    imports.add(x.text);
                }else if(d.getSourceFile()===sf&&!roots.some(b=>inside(d,b))){
                    if(!ts.isVariableDeclaration(d)||d.initializer||!['22:testDir','23:cg'].includes(line(d)+':'+d.name.getText(sf)))throw Error('unreviewed context outer binding '+l+':'+x.text);
                    outer.add(line(d)+':'+d.name.getText(sf));
                }
            }
        }
        ts.forEachChild(x,audit);
    }
    for(const r of roots)audit(r);
    if(!imports.has('expect')||!imports.has('CodeGraph'))throw Error('missing original context API assertion '+l);
    rows.push({line:l,imports:[...imports].sort(),outer:[...outer].sort(),unresolved:[...unresolved].sort(),methods:[...methods].sort(),hooks:scopes.map(line).sort((a,b)=>a-b)});
}
function visit(n){if(ts.isCallExpression(n)&&wanted.has(line(n))&&n.expression.getText(sf)==='it')site(n);ts.forEachChild(n,visit);}
visit(sf);
if(found.size!==wanted.size)throw Error('missing context audit declaration');
rows.sort((a,b)=>a.line-b.line);
process.stdout.write(JSON.stringify({imports:inventory,rows}));
