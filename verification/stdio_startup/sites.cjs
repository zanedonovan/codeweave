// Inventory literal test declarations and direct expect calls without expanding mocks.
const fs = require('node:fs');
const path = require('node:path');
const ts = require(require.resolve('typescript', {paths:[path.resolve(process.argv[2])]}));
const {file,source} = JSON.parse(fs.readFileSync(0,'utf8'));
const sf = ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length) throw Error('invalid TypeScript');
const sites=[];
function visit(n,parents){
  if(ts.isCallExpression(n)){
    const [label,body]=n.arguments,fn=n.expression.getText(sf);
    if(fn==='describe'||fn===`describe.skipIf(process.platform === 'win32')`){
      if(!ts.isStringLiteral(label)||!ts.isArrowFunction(body)) throw Error('unexpected suite');
      visit(body,[...parents,label.text]);return;
    }
    if(fn==='it'){
      if(!ts.isStringLiteral(label)||!ts.isArrowFunction(body)||!parents.length) throw Error('unexpected test');
      let count=0;
      function ex(x){if(ts.isCallExpression(x)&&x.expression.getText(sf)==='expect')count++;ts.forEachChild(x,ex);}
      ex(body);
      sites.push({file,title:parents.concat(label.text).join(' '),line:sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1,expect_sites:count,parameter_id:null});return;
    }
  }
  ts.forEachChild(n,c=>visit(c,parents));
}
visit(sf,[]);process.stdout.write(JSON.stringify(sites));
