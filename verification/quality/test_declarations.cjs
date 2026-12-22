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
          ...(staticTitle?{}:{dynamic:true})});
      }
    }
    ts.forEachChild(n,visit);
  }
  visit(sf); suites[name]=rows;
}
process.stdout.write(JSON.stringify(suites));
