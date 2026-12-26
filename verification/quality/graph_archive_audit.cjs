'use strict';
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const extraction=file==='extraction.test.ts';
if(!extraction&&file!=='resolution.test.ts')throw Error('wrong graph source');
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('unparseable graph source');
const opts={noLib:true,noResolve:true};
const host=ts.createCompilerHost(opts);host.getSourceFile=f=>f===file?sf:undefined;host.fileExists=f=>f===file;host.readFile=f=>f===file?source:undefined;
const checker=ts.createProgram([file],opts,host).getTypeChecker();
const common=[['vitest',extraction?['describe','it','expect','beforeAll','beforeEach','afterEach']:['describe','it','expect','beforeEach','afterEach'],false],['fs',['* as fs'],false],['path',['* as path'],false],['os',['* as os'],false],['../src',['CodeGraph'],false]];
const inventory=extraction?[...common,['../src/extraction',['extractFromSource','scanDirectory','buildDefaultIgnore','discoverEmbeddedRepoRoots','buildScopeIgnore'],false],['../src/extraction/grammars',['detectLanguage','isLanguageSupported','getSupportedLanguages','initGrammars','loadAllGrammars','isSourceFile'],false],['../src/extraction/languages/c-cpp',['stripCppTemplateArgs','blankCppExportMacros','blankCppInlineMacros','blankMetalAttributes','blankCudaConstructs','blankCppAnnotationMacroCalls','blankCppApiPrefixMacros','blankCppInlineAnnotationMacros','blankCLeadingAttrMacros','recoverMangledCppName'],false],['../src/utils',['normalizePath'],false]]:
    [...common,['../src/types',['Node','UnresolvedReference'],false],['../src/resolution',['ReferenceResolver','createResolver','ResolutionContext'],false],['../src/resolution/name-matcher',['matchReference','resolveMethodOnType','matchByQualifiedName','preferCallSiteFile','matchMethodCall'],false],['../src/resolution/import-resolver',['resolveImportPath','extractImportMappings','resolveJvmImport','loadCppIncludeDirs','clearCppIncludeDirCache','isPhpIncludePathRef'],false],['../src/resolution/types',['UnresolvedRef'],true],['../src/resolution/frameworks',['detectFrameworks','getAllFrameworkResolvers'],false],['../src/db/queries',['QueryBuilder'],false],['../src/db',['DatabaseConnection'],false]];
const actual=sf.statements.filter(ts.isImportDeclaration).map(d=>{
    const c=d.importClause,b=c?.namedBindings;
    if(!ts.isStringLiteral(d.moduleSpecifier)||!c||c.name||!b)throw Error('unsupported graph import declaration');
    const names=ts.isNamespaceImport(b)?['* as '+b.name.text]:[...b.elements].map(e=>{if(e.propertyName||e.isTypeOnly)throw Error('aliased/type import element');return e.name.text;});
    return [d.moduleSpecifier.text,names,c.isTypeOnly];
});
if(JSON.stringify(actual)!==JSON.stringify(inventory))throw Error('changed graph import inventory');
const allowed=new Map([['expect','vitest'],['fs','fs'],['path','path'],['os','os'],['CodeGraph','../src'],['DatabaseConnection','../src/db'],['initGrammars','../src/extraction/grammars'],['loadAllGrammars','../src/extraction/grammars']]);
const graphMethods=new Set(['indexAll','resolveReferences','close','destroy','getNode','getNodesByKind','getNodesByName','getIncomingEdges','getOutgoingEdges','getCallers','searchNodes','getStats','getDetectedFrameworks','getImpactRadius','getFileDependents']);
const namespaceMethods={fs:new Set(['writeFileSync','mkdirSync','mkdtempSync','rmSync','existsSync']),path:new Set(['join','dirname']),os:new Set(['tmpdir']),CodeGraph:new Set(['init','initSync']),DatabaseConnection:new Set(['open']),Promise:new Set(['all'])};
const outerLines=extraction?[5181,5182,5318,5319,5399,5400,5485,5486,5591,5592,5654,5655,5726,5727,5807,5808,5896,5897,5993,5994,6110,6111,6143,6144,6184,6185,6250,6251,6282,6283,6320,6321,6361,6362,6468,6469,6511,6512,6548,6549,6584,6585]:[30,31];
const helpers=new Set(extraction?['31:createTempDir','36:cleanupTempDir','8965:rustProject']:[]);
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
    const php=file==='resolution.test.ts'&&[3286,3323,3357].includes(l);
    function audit(x){
        if(seen.has(x))return;seen.add(x);
        if(ts.isTypeNode(x))return;
        if(ts.isNewExpression(x))throw Error('unapproved constructor '+l);
        if(ts.isCallExpression(x)){
            const e=x.expression;
            if(e.kind===ts.SyntaxKind.ImportKeyword||ts.isElementAccessExpression(e)||ts.isIdentifier(e)&&['require','eval','Function'].includes(e.text))throw Error('unbridged dynamic invocation '+l);
            if(ts.isPropertyAccessExpression(e)){
                const owner=e.expression.getText(sf),name=e.name.text;
                if(Object.hasOwn(namespaceMethods,owner)){
                    if(!namespaceMethods[owner].has(name)||(owner==='DatabaseConnection'&&!php))throw Error('unbridged namespace operation '+l+':'+owner+'.'+name);
                    methods.add(owner+'.'+name);
                }else if(owner==='cg'){
                    if(!graphMethods.has(name))throw Error('unbridged graph method '+l+':'+name);
                    methods.add('cg.'+name);
                }else if(['getDb','prepare','all'].includes(name)){
                    if(!php)throw Error('unbridged SQL API '+l);
                    methods.add('sql.'+name);
                }
            }
        }
        if(ts.isIdentifier(x)){
            if(ts.isPropertyAccessExpression(x.parent)&&x.parent.name===x)return;
            if(ts.isPropertyAssignment(x.parent)&&x.parent.name===x&&!ts.isComputedPropertyName(x.parent.name))return;
            const symbol=checker.getSymbolAtLocation(x);
            if(!symbol){
                const permit=extraction?['Object','JSON']:['JSON','Promise'];
                if(!permit.includes(x.text))throw Error('unresolved graph identifier '+l+':'+x.text);
                unresolved.add(x.text);
            }else for(const d of symbol.declarations??[]){
                if(ts.isImportSpecifier(d)||ts.isNamespaceImport(d)||ts.isImportClause(d)){
                    let imp=d;while(imp&&!ts.isImportDeclaration(imp))imp=imp.parent;
                    if(!imp||allowed.get(x.text)!==imp.moduleSpecifier.text||x.text==='DatabaseConnection'&&!php||!extraction&&['initGrammars','loadAllGrammars'].includes(x.text))throw Error('unbridged graph import '+l+':'+x.text);
                    imports.add(x.text);
                }else if(d.getSourceFile()===sf&&!roots.some(b=>inside(d,b))){
                    if(ts.isFunctionDeclaration(d)&&d.body){
                        const key=line(d)+':'+d.name?.getText(sf);
                        if(!helpers.has(key))throw Error('unreviewed graph helper '+l+':'+key);
                        outer.add(key);roots.push(d);audit(d.body);
                    }else if(ts.isVariableDeclaration(d)){
                        const key=line(d)+':'+d.name.getText(sf);
                        if(!outerLines.includes(line(d))||!['cg','tempDir'].includes(d.name.getText(sf))||d.initializer)throw Error('unreviewed graph scope '+l+':'+key);
                        outer.add(key);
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
