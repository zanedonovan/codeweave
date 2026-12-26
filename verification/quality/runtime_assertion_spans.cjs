// Exact matcher source anchors in independently pinned original declaration bodies.
// A stack frame in setup/index/adapter invocation is not an assertion witness.
const fs = require('node:fs');
const path = require('node:path');
const ts = require(require.resolve('typescript', {paths: [path.resolve(process.argv[2])]}));
const files = JSON.parse(fs.readFileSync(0, 'utf8'));
const output = [];
for (const [file, input] of Object.entries(files).sort(([a],[b]) => a.localeCompare(b))) {
  const sf = ts.createSourceFile(file, input.source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
  if (sf.parseDiagnostics.length) throw Error('original test parse failed');
  const selected = new Set(input.lines);
  const seen = new Set();
  const location = offset => {
    const p = sf.getLineAndCharacterOfPosition(offset);
    // TypeScript character offsets and Vitest columns are UTF-16, one-based here.
    return [p.line + 1, p.character + 1];
  };
  const start = node => location(node.getStart(sf));
  const end = node => location(node.getEnd());
  function visit(node) {
    if (ts.isCallExpression(node) && ts.isIdentifier(node.expression) && ['it', 'test'].includes(node.expression.text)) {
      const line = start(node)[0];
      if (selected.has(line)) {
        if (seen.has(line)) throw Error('ambiguous declaration line');
        seen.add(line);
        const body = node.arguments[1];
        if (!body || !(ts.isArrowFunction(body) || ts.isFunctionExpression(body))) throw Error('unrecognized assertion body');
        let count = 0;
        const matchers = [];
        function find(n) {
          if (ts.isCallExpression(n) && ts.isIdentifier(n.expression) && n.expression.text === 'expect') {
            count++;
            // Follow only the receiver chain rooted at this expect(). The
            // first method invocation is the actual matcher. A dynamic matcher
            // has no reliable name-token anchor, so cannot qualify a raw red.
            let chain = n;
            while (chain.parent && ts.isPropertyAccessExpression(chain.parent) && chain.parent.expression === chain) {
              chain = chain.parent;
              if (chain.parent && ts.isCallExpression(chain.parent) && chain.parent.expression === chain) {
                const invocation = chain.parent;
                matchers.push({name: chain.name.text, matcher_start: start(chain.name), matcher_end: end(chain.name),
                  expression_start: start(invocation), expression_end: end(invocation)});
                break;
              }
            }
          }
          ts.forEachChild(n, find);
        }
        find(body);
        output.push({file, line, expect_sites: count, matchers});
        return;
      }
    }
    ts.forEachChild(node, visit);
  }
  visit(sf);
  if (seen.size !== selected.size) throw Error('missing selected assertion declaration');
}
process.stdout.write(JSON.stringify(output));
