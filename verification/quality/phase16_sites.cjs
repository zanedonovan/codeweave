// Independent source census. Observe literal Vitest titles, never evaluate fixture code.
// The only computed names admitted are c.lang from the three specific constant tables.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const ts = require(require.resolve('typescript', {paths: [path.resolve(process.argv[2])]}));
const {file, source, lines} = JSON.parse(fs.readFileSync(0, 'utf8'));
const sf = ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
if (sf.parseDiagnostics.length) throw Error('unparseable upstream file');
const wanted = new Set(lines);
if (wanted.size !== lines.length) throw Error('repeated requested declaration');
const results = [], found = new Set();
const tables = new Map([[1970,'cases'],[2074,'typedParamCases'],[2115,'pascalMethodCases']]);
const line = n => sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
function ancestors(n) {
  const xs=[]; for (let p=n.parent;p;p=p.parent) xs.push(p); return xs;
}
function variants(n, title, parents) {
  if (ts.isStringLiteralLike(title)) return [{leaf:title.text,parameter_id:null,parameter_origin:null}];
  if (file!=='resolution.test.ts' || !tables.has(line(n)) || !ts.isTemplateExpression(title)
      || title.templateSpans.length!==1 || title.templateSpans[0].expression.getText(sf)!=='c.lang') throw Error('unrecognized title expression');
  const foo=parents.find(ts.isForOfStatement), table=tables.get(line(n));
  if(!foo || foo.expression.getText(sf)!==table || foo.initializer.getText(sf)!=='const c' || !ts.isBlock(foo.parent)) throw Error('wrong table binding');
  const decls=foo.parent.statements.filter(s=>ts.isVariableStatement(s) && s.end<foo.pos+1)
    .flatMap(s=>Array.from(s.declarationList.declarations)).filter(d=>d.name.getText(sf)===table);
  if(decls.length!==1 || !(decls[0].parent.flags & ts.NodeFlags.Const) || !ts.isArrayLiteralExpression(decls[0].initializer)) throw Error('unrecognized table declaration');
  const ids=new Set();
  return decls[0].initializer.elements.map((row,index)=>{
    if(!ts.isObjectLiteralExpression(row)||row.properties.some(p=>!ts.isPropertyAssignment(p))) throw Error('nonliteral original table');
    const names=row.properties.filter(p=>p.name.getText(sf)==='lang');
    if(names.length!==1 || !ts.isStringLiteralLike(names[0].initializer))throw Error('wrong local table key');
    const lang=names[0].initializer.text;if(ids.has(lang))throw Error('duplicate parameter');ids.add(lang);
    return {leaf:title.head.text+lang+title.templateSpans[0].literal.text,parameter_id:lang,parameter_origin:{binding:table,index,line:line(row)}};
  });
}
function inspect(n) {
  if(!ts.isCallExpression(n)||!wanted.has(line(n)))return;
  const fn=n.expression.getText(sf), condition=fn==='it.runIf(process.platform === \'win32\')'?'windows':
        fn==='it.runIf(process.platform !== \'win32\')'?'posix':null;
  if(fn!=='it' && fn!=='test' && !condition)return;
  const [title, body]=n.arguments;
  if(!title||!body||(!ts.isArrowFunction(body)&&!ts.isFunctionExpression(body)))throw Error('missing test callback');
  const parents=ancestors(n),groups=parents.filter(p=>ts.isCallExpression(p)&&p.expression.getText(sf).startsWith('describe'));
  const prefix=groups.reverse().map(p=>{
    const pinnedGuard=file==='symbol-lookup.test.ts'&&require('node:crypto').createHash('sha256').update(source).digest('hex')==='2cd56c2af2a64eb90111b69f2e7fc121946abbb62ad6d10d00b5b4374fb91fbd'&&p.expression.getText(sf)==='describe.skipIf(!HAS_SQLITE)';
    if((p.expression.getText(sf)!=='describe'&&!pinnedGuard)||!ts.isStringLiteralLike(p.arguments[0]))throw Error('unrecognized original describe');
    return p.arguments[0].text;
  });
  let expect_sites=0;function count(x){if(ts.isCallExpression(x)&&x.expression.getText(sf)==='expect')expect_sites++;ts.forEachChild(x,count);}
  count(body);if(!expect_sites||found.has(line(n)))throw Error('empty or repeated test declaration');found.add(line(n));
  for(const {leaf,...parameter} of variants(n,title,parents)) results.push({file,line:line(n),title:[...prefix,leaf].join(' '),expect_sites,condition,...parameter});
}
function visit(n) {inspect(n);ts.forEachChild(n,visit);}
visit(sf);
if(found.size!==wanted.size)throw Error('unrecognized test declaration line(s): '+lines.filter(x=>!found.has(x)));
process.stdout.write(JSON.stringify(results));
