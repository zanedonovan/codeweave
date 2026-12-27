/* Identify test declaration sites, not executed parameter rows or runtime test counts. */
const cp = require('node:child_process'), fs = require('node:fs'), path = require('node:path');
const root = path.resolve(process.argv[2]);
const ts = require(require.resolve('typescript', {paths:[root]}));
function expr(n) {
  if (!n) return '';
  if (ts.isIdentifier(n)) return n.text;
  if (ts.isPropertyAccessExpression(n)) return expr(n.expression)+'.'+n.name.text;
  if (ts.isTaggedTemplateExpression(n) || ts.isCallExpression(n)) return expr(ts.isCallExpression(n)?n.expression:n.tag);
  return '';
}
// A real Vitest fullName includes enclosing describe names. Match direct static
// descriptions only, never guess through dynamic/specialized test generators.
function fullName(node, title) {
  const groups = [];
  for (let n=node.parent; n; n=n.parent) {
    if (!ts.isCallExpression(n) || !/^describe(?:\.|$)/.test(expr(n.expression))) continue;
    const sf=n.getSourceFile();
    const pinnedGuard=sf.fileName==='__tests__/symbol-lookup.test.ts'&&require('node:crypto').createHash('sha256').update(sf.text).digest('hex')==='2cd56c2af2a64eb90111b69f2e7fc121946abbb62ad6d10d00b5b4374fb91fbd'&&n.expression.getText(sf)==='describe.skipIf(!HAS_SQLITE)';
    if ((expr(n.expression)!=='describe'&&!pinnedGuard) || !ts.isStringLiteralLike(n.arguments[0])) return null;
    groups.unshift(n.arguments[0].text);
  }
  return [...groups,title].join(' ');
}
const portable = process.argv.includes('--portable-titles');
const allTitles = process.argv.includes('--all-static-titles');
const portableSuites = new Set(['include-config','exclude-config','extension-mapping','android-res-exclusion']
  .map(name=>'__tests__/'+name+'.test.ts'));
const suites = {};
for (const name of cp.execFileSync('git',['-C',root,'ls-files','-z','--','__tests__']).toString().split('\0').filter(s=>s.endsWith('.test.ts')).sort()) {
  const src = fs.readFileSync(path.join(root,name),'utf8');
  const sf = ts.createSourceFile(name,src,ts.ScriptTarget.Latest,true);
  const lineno = n => sf.getLineAndCharacterOfPosition(n).line + 1;
  const rows = [];
  function visit(n) {
    if (ts.isCallExpression(n)) {
      const form = expr(n.expression);
      const built = n.parent && (ts.isCallExpression(n.parent) && n.parent.expression===n || ts.isPropertyAccessExpression(n.parent) && n.parent.expression===n);
      // Parameterized/conditional forms: register outer declaration; not it.each(table) or it.runIf(condition).
      if (!built && /^(it|test)(\.|$)/.test(form) && n.arguments.length &&
            (n.arguments.slice(1).some(v=>ts.isArrowFunction(v)||ts.isFunctionExpression(v)) ||
             /\.(todo|skip)$/.test(form) || (n.arguments.length===2 && ts.isIdentifier(n.arguments[1])))) {
        const first=n.arguments[0], staticTitle=ts.isStringLiteralLike(first);
        rows.push({line:lineno(n.getStart(sf)),end:lineno(n.getEnd()),title:staticTitle?first.text:first.getText(sf),form,
          ...((allTitles || portable && portableSuites.has(name)) && staticTitle ? {full_title:fullName(n,first.text)} : {}),
          ...(staticTitle?{}:{dynamic:true})});
      }
    }
    ts.forEachChild(n,visit);
  }
  visit(sf); suites[name]=rows;
}
process.stdout.write(JSON.stringify(suites));
