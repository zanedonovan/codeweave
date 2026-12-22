// Expand only string-literal rows of the two known it.each declarations.
// This is an independent static identity check, never an evaluator of test code.
const fs = require('node:fs');
const path = require('node:path');
const ts = require(require.resolve('typescript', {paths:[path.resolve(process.argv[2])]}));
const sf = ts.createSourceFile('installer-targets.test.ts', fs.readFileSync(0,'utf8'), ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if (sf.parseDiagnostics.length) throw Error('unparseable original');
const answers=[];
const scope='Installer targets — TOML serializer (Codex backbone)';
const extras=new Set([1581,1634,1644,1660]);
function scan(node, parents){
  if(ts.isCallExpression(node)){
    const expr=node.expression, first=node.arguments[0], body=node.arguments[1];
    if(ts.isIdentifier(expr)&&expr.text==='describe'&&ts.isStringLiteralLike(first)){
      scan(body,[...parents,first.text]);return;
    }
    const line=sf.getLineAndCharacterOfPosition(node.getStart(sf)).line+1;
    if(parents.join(' ')===scope || extras.has(line)){
      let variants;
      if(ts.isIdentifier(expr)&&expr.text==='it'&&ts.isStringLiteralLike(first)) variants=[first.text];
      else if(ts.isCallExpression(expr)&&expr.expression.getText(sf)==='it.each'){
        const data=expr.arguments[0];
        if(!ts.isStringLiteralLike(first)||!ts.isArrayLiteralExpression(data)||first.text.split('%s').length!==2)throw Error('unsupported title expansion');
        variants=data.elements.map(row=>{
          if(!ts.isArrayLiteralExpression(row)||row.elements.length!==2||!row.elements.every(ts.isStringLiteralLike))throw Error('nonliteral original table');
          return first.text.replace('%s',row.elements[0].text);
        });
      }
      if(variants){
        if(!ts.isArrowFunction(body)&&!ts.isFunctionExpression(body))throw Error('nonliteral body');
        let hits=0;
        function count(n){if(ts.isCallExpression(n)&&ts.isIdentifier(n.expression)&&n.expression.text==='expect')hits++;ts.forEachChild(n,count);}
        count(body); if(!hits)throw Error('zero source assertions');
        for(const t of variants)answers.push({file:sf.fileName,line,title:[...parents,t].join(' '),expect_sites:hits,reference_only:extras.has(line)});
        return;
      }
    }
  }
  ts.forEachChild(node,n=>scan(n,parents));
}
scan(sf,[]);process.stdout.write(JSON.stringify(answers));
