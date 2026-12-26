'use strict';
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const framework=file==='frameworks-integration.test.ts';
const php=file==='php-property-receiver-resolution.test.ts';
const helperLines={
 'cfml-inheritance-resolution.test.ts':['38:write','44:load','58:has'],
 'cfml-receiver-inference.test.ts':['38:write','44:load','61:hasCall','66:userService','67:orderService'],
 'php-property-receiver-resolution.test.ts':['50:write','56:load','70:hasCall','74:callsMethodNamed','77:greeter'],
 'c-fnptr-synthesizer.test.ts':['38:write','44:load','58:has'],
};
if(!framework&&!Object.hasOwn(helperLines,file))throw Error('wrong framework graph source');
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('unparseable graph source');
const opts={noLib:true,noResolve:true};
const host=ts.createCompilerHost(opts);host.getSourceFile=f=>f===file?sf:undefined;host.fileExists=f=>f===file;host.readFile=f=>f===file?source:undefined;
const checker=ts.createProgram([file],opts,host).getTypeChecker();
const prefix=framework?'':'node:';
const common=[['vitest',framework?['describe','it','expect','beforeAll','afterEach']:['describe','it','expect','beforeEach','afterEach'],false],[prefix+'fs',['* as fs'],false],[prefix+'path',['* as path'],false],[prefix+'os',['* as os'],false],['../src',['CodeGraph'],false]];
const inventory=framework?[...common,['../src/extraction/grammars',['initGrammars','loadAllGrammars'],false]]:php?[...common,['../src/types',['Node'],false],['../src/resolution',['ResolutionContext'],false],['../src/resolution/name-matcher',['matchMethodCall'],false],['../src/resolution/types',['UnresolvedRef'],true]]:common;
const actual=sf.statements.filter(ts.isImportDeclaration).map(d=>{
    const c=d.importClause,b=c?.namedBindings;
    if(!ts.isStringLiteral(d.moduleSpecifier)||!c||c.name||!b)throw Error('unsupported graph import declaration');
    const names=ts.isNamespaceImport(b)?['* as '+b.name.text]:[...b.elements].map(e=>{if(e.propertyName||e.isTypeOnly)throw Error('aliased/type import element');return e.name.text;});
    return [d.moduleSpecifier.text,names,c.isTypeOnly];
});
if(JSON.stringify(actual)!==JSON.stringify(inventory))throw Error('changed graph import inventory');
const allowed=new Map([['expect','vitest'],['fs',prefix+'fs'],['path',prefix+'path'],['os',prefix+'os'],['CodeGraph','../src'],['initGrammars','../src/extraction/grammars'],['loadAllGrammars','../src/extraction/grammars']]);
const graphMethods=new Set(['indexAll','close','destroy','getNode','getNodesByKind','getNodesByName','getNodesInFile','getIncomingEdges','getOutgoingEdges','getCallers','getCallees']);
const namespaceMethods={fs:new Set(['writeFileSync','mkdirSync','mkdtempSync','rmSync','existsSync']),path:new Set(['join','dirname']),os:new Set(['tmpdir']),CodeGraph:new Set(['init','initSync']),Promise:new Set(['all'])};
const outerLines=framework?[22,70,117,166,315,743,871,942,1045,1098,1231]:[php?46:34];
const helpers=new Set(framework?['1104:writeMultiModuleRepo']:helperLines[file]??[]);
const exactSql=new Set([
 "SELECT s.name src, s.file_path srcFile, t.name tgt, t.file_path tgtFile, e.kind kind FROM edges e JOIN nodes s ON s.id = e.source JOIN nodes t ON t.id = e.target WHERE e.kind IN ('extends', 'implements')",
 "SELECT s.name src, t.name tgt, t.qualified_name tgtQn FROM edges e JOIN nodes s ON s.id = e.source JOIN nodes t ON t.id = e.target WHERE e.kind = 'calls' AND t.kind = 'method'",
 "SELECT name, qualified_name qn FROM nodes WHERE kind = 'method'",
 "SELECT s.name src, t.name tgt, json_extract(e.metadata,'$.via') via FROM edges e JOIN nodes s ON s.id = e.source JOIN nodes t ON t.id = e.target WHERE json_extract(e.metadata,'$.synthesizedBy') = 'fn-pointer-dispatch'",
]);
const wanted=new Set(lines),found=new Set(),rows=[];
if(wanted.size!==lines.length)throw Error('duplicate graph audit site');
const line=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
const inside=(d,b)=>d.getStart(sf)>=b.getStart(sf)&&d.end<=b.end;
function site(n){
    const l=line(n),body=n.arguments[1];
    if(found.has(l)||!ts.isStringLiteralLike(n.arguments[0])||!body||(!ts.isArrowFunction(body)&&!ts.isFunctionExpression(body)))throw Error('wrong graph test shape');
    found.add(l);
    const ancestors=[sf];
    for(let p=n.parent;p;p=p.parent)if(ts.isBlock(p)&&ts.isCallExpression(p.parent?.parent)&&p.parent.parent.expression.getText(sf)==='describe')ancestors.push(p);
    const scopes=[];
    for(const scope of ancestors)for(const statement of scope.statements??[]){
        if(!ts.isExpressionStatement(statement)||!ts.isCallExpression(statement.expression))continue;
        const call=statement.expression,name=call.expression.getText(sf);
        if(!['beforeAll','beforeEach','afterEach'].includes(name))continue;
        if(call.arguments.length!==1||!ts.isArrowFunction(call.arguments[0]))throw Error('unsupported graph hook');
        scopes.push(call.arguments[0]);
    }
    const seen=new Set(),imports=new Set(),outer=new Set(),unresolved=new Set(),methods=new Set();
    const roots=[body,...scopes];

    function audit(x){
        if(seen.has(x))return;seen.add(x);
        if(ts.isTypeNode(x))return;
        if(ts.isNewExpression(x)&&!(framework&&l===475&&x.expression.getText(sf)==='Set'&&!checker.getSymbolAtLocation(x.expression)&&x.arguments?.length===1&&x.arguments[0].getText(sf)==='findUser.map((n) => n.id)'))throw Error('unapproved constructor '+l);
        if(ts.isCallExpression(x)){
            const e=x.expression;
            if(e.kind===ts.SyntaxKind.ImportKeyword||ts.isElementAccessExpression(e)||ts.isIdentifier(e)&&['require','eval','Function'].includes(e.text))throw Error('unbridged dynamic invocation '+l);
            if(ts.isPropertyAccessExpression(e)){
                const owner=e.expression.getText(sf),name=e.name.text;
                if(Object.hasOwn(namespaceMethods,owner)){
                    if(!namespaceMethods[owner].has(name))throw Error('unbridged namespace operation '+l+':'+owner+'.'+name);
                    methods.add(owner+'.'+name);
                }else if(owner==='cg'){
                    if(!graphMethods.has(name))throw Error('unbridged graph method '+l+':'+name);
                    methods.add('cg.'+name);
                }else if(['prepare','all'].includes(name)){
                    if(framework)throw Error('unexpected SQL API '+l);
                    if(name==='prepare'){
                        if(owner!=='db'||x.arguments.length!==1||!ts.isStringLiteralLike(x.arguments[0])||!exactSql.has(x.arguments[0].text.trim().replace(/\s+/g,' ')))throw Error('unapproved SQL observation '+l);
                    }else if(!ts.isCallExpression(e.expression)||!ts.isPropertyAccessExpression(e.expression.expression)||e.expression.expression.name.text!=='prepare'||x.arguments.length)throw Error('unapproved SQL execution '+l);
                    methods.add('sql.'+name);
                }
            }
        }
        if(ts.isIdentifier(x)){
            if(ts.isPropertyAccessExpression(x.parent)&&x.parent.name===x)return;
            if(ts.isPropertyAssignment(x.parent)&&x.parent.name===x&&!ts.isComputedPropertyName(x.parent.name))return;
            const symbol=checker.getSymbolAtLocation(x);
            if(!symbol){
                const permit=['Object','JSON','Promise','Boolean',...(framework&&l===475?['Set']:[])];
                if(!permit.includes(x.text))throw Error('unresolved graph identifier '+l+':'+x.text);
                unresolved.add(x.text);
            }else for(const d of symbol.declarations??[]){
                if(ts.isImportSpecifier(d)||ts.isNamespaceImport(d)||ts.isImportClause(d)){
                    let imp=d;while(imp&&!ts.isImportDeclaration(imp))imp=imp.parent;
                    if(!imp||allowed.get(x.text)!==imp.moduleSpecifier.text||!framework&&['initGrammars','loadAllGrammars'].includes(x.text))throw Error('unbridged graph import '+l+':'+x.text);
                    imports.add(x.text);
                }else if(d.getSourceFile()===sf&&!roots.some(b=>inside(d,b))){
                    if(ts.isFunctionDeclaration(d)&&d.body){
                        const key=line(d)+':'+d.name?.getText(sf);
                        if(!helpers.has(key))throw Error('unreviewed graph helper '+l+':'+key);
                        outer.add(key);roots.push(d);audit(d.body);
                    }else if(ts.isVariableDeclaration(d)){
                        const key=line(d)+':'+d.name.getText(sf);
                        if(helpers.has(key)){
                            if(!d.initializer||!ts.isArrowFunction(d.initializer)&&!ts.isStringLiteralLike(d.initializer))throw Error('unreviewed framework helper '+l+':'+key);
                            outer.add(key);roots.push(d);audit(d.initializer);
                        }else{
                            if(!outerLines.includes(line(d))||!['tmpDir','dir'].includes(d.name.getText(sf))||d.initializer)throw Error('unreviewed graph scope '+l+':'+key);
                            outer.add(key);
                        }
                    }else if(ts.isParameter(d)||ts.isBindingElement(d))throw Error('unreviewed graph bound identifier '+l+':'+x.text);
                }
            }
        }
        ts.forEachChild(x,audit);
    }
    for(const r of [...roots])audit(r);
    if(!imports.has('expect')||!imports.has('CodeGraph'))throw Error('no original graph API observation '+l);
    rows.push({line:l,imports:[...imports].sort(),outer:[...outer].sort(),unresolved:[...unresolved].sort(),methods:[...methods].sort(),hooks:scopes.map(line).sort((a,b)=>a-b)});
}
function visit(n){if(ts.isCallExpression(n)&&wanted.has(line(n))&&n.expression.getText(sf)==='it')site(n);ts.forEachChild(n,visit);}
visit(sf);
if(found.size!==wanted.size)throw Error('missing graph audit declaration');
rows.sort((a,b)=>a.line-b.line);
process.stdout.write(JSON.stringify({imports:inventory,rows}));
