'use strict';
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const swift=file==='swift-objc-bridge.test.ts';
if(!swift&&file!=='strip-comments.test.ts')throw Error('unexpected source utility file');
const names=swift?['objcSelectorForSwiftMethod','objcSelectorForSwiftInit','objcAccessorsForSwiftProperty','swiftBaseNamesForObjcSelector','detectExplicitObjcName','isObjcExposed']:['stripCommentsForRegex'];
const alias=swift?'../src/resolution/swift-objc-bridge':'../src/resolution/strip-comments';
const inventory=[['vitest',['describe','it','expect']],[alias,names]];
const opts={noLib:true,noResolve:true};
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('unparseable utility original');
const host=ts.createCompilerHost(opts);host.getSourceFile=f=>f===file?sf:undefined;host.fileExists=f=>f===file;host.readFile=f=>f===file?source:undefined;
const checker=ts.createProgram([file],opts,host).getTypeChecker();
const actual=sf.statements.filter(ts.isImportDeclaration).map(d=>{
    const c=d.importClause,b=c?.namedBindings;
    if(!ts.isStringLiteral(d.moduleSpecifier)||!c||c.name||c.isTypeOnly||!b||!ts.isNamedImports(b))throw Error('unsupported utility import');
    return [d.moduleSpecifier.text,[...b.elements].map(e=>{if(e.propertyName||e.isTypeOnly)throw Error('aliased/type utility import');return e.name.text;})];
});
if(JSON.stringify(actual)!==JSON.stringify(inventory))throw Error('changed utility import inventory');
const arity={'objcSelectorForSwiftMethod':[2,3],'objcSelectorForSwiftInit':[2,3],'objcAccessorsForSwiftProperty':[1,2],'swiftBaseNamesForObjcSelector':[1],'detectExplicitObjcName':[1],'isObjcExposed':[1],'stripCommentsForRegex':[2]};
const wanted=new Set(lines),found=new Set(),rows=[];
if(wanted.size!==lines.length)throw Error('duplicate utility declaration');
const line=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
function site(n){
    const l=line(n),body=n.arguments[1];
    if(found.has(l)||!ts.isStringLiteralLike(n.arguments[0])||!body||(!ts.isArrowFunction(body)&&!ts.isFunctionExpression(body)))throw Error('wrong utility body');
    found.add(l);
    const imports=new Set(),calls=[];
    function audit(x){
        if(ts.isTypeNode(x))return;
        if(ts.isNewExpression(x))throw Error('unapproved utility constructor '+l);
        if(ts.isCallExpression(x)){
            const e=x.expression;
            if(e.kind===ts.SyntaxKind.ImportKeyword||ts.isElementAccessExpression(e)||ts.isIdentifier(e)&&['require','eval','Function'].includes(e.text))throw Error('unbridged dynamic utility invocation '+l);
        }
        if(ts.isIdentifier(x)){
            if(ts.isPropertyAccessExpression(x.parent)&&x.parent.name===x)return;
            if(ts.isPropertyAssignment(x.parent)&&x.parent.name===x)return;
            const symbol=checker.getSymbolAtLocation(x);
            if(!symbol)throw Error('unresolved utility identifier '+l+':'+x.text);
            for(const d of symbol.declarations??[]){
                if(ts.isImportSpecifier(d)||ts.isNamespaceImport(d)||ts.isImportClause(d)){
                    let imp=d;while(imp&&!ts.isImportDeclaration(imp))imp=imp.parent;
                    if(!imp||!(x.text==='expect'&&imp.moduleSpecifier.text==='vitest'||names.includes(x.text)&&imp.moduleSpecifier.text===alias))throw Error('unbridged utility binding '+l+':'+x.text);
                    if(names.includes(x.text)){
                        const c=x.parent;
                        if(!ts.isCallExpression(c)||c.expression!==x||!arity[x.text].includes(c.arguments.length))throw Error('unbridged utility value/arity '+l+':'+x.text);
                        calls.push({name:x.text,arity:c.arguments.length,line:line(c)});
                    }
                    imports.add(x.text);
                }else if(d.getSourceFile()===sf && !(d.getStart(sf)>=body.getStart(sf)&&d.end<=body.end)){
                    if(ts.isVariableDeclaration(d)||ts.isFunctionDeclaration(d)||ts.isParameter(d)||ts.isBindingElement(d))throw Error('unreviewed outer utility binding '+l+':'+x.text);
                }
            }
        }
        ts.forEachChild(x,audit);
    }
    audit(body);
    if(!imports.has('expect')||!calls.length)throw Error('no source utility API observation '+l);
    rows.push({line:l,imports:[...imports].sort(),calls});
}
function visit(n){if(ts.isCallExpression(n)&&wanted.has(line(n))&&n.expression.getText(sf)==='it')site(n);ts.forEachChild(n,visit);}
visit(sf);
if(found.size!==wanted.size)throw Error('missing utility declaration');
rows.sort((a,b)=>a.line-b.line);
process.stdout.write(JSON.stringify({imports:inventory,rows}));
