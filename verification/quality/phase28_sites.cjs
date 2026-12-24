// Independent source census of the two startup suites, including their POSIX guard.
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('invalid pinned source');
const want=new Set(lines), seen=new Set(),out=[];
function visit(n,parents,guard){
 if(ts.isCallExpression(n)){
  const fn=n.expression.getText(sf),[label,body]=n.arguments;
  if(fn==='describe'||fn==="describe.skipIf(process.platform === 'win32')"){
   if(!ts.isStringLiteral(label)||!ts.isArrowFunction(body))throw Error('unexpected suite');
   visit(body,[...parents,label.text],fn==='describe'?guard:'posix');return;
  }
  if(fn==='it'){
   if(!ts.isStringLiteral(label)||!ts.isArrowFunction(body)||!parents.length)throw Error('unexpected test');
   const line=sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
   if(!want.has(line)||seen.has(line))throw Error('unexpected or duplicate original test body');
   let count=0;function ex(x){if(ts.isCallExpression(x)&&x.expression.getText(sf)==='expect')count++;ts.forEachChild(x,ex);}
   ex(body);if(!count)throw Error('empty literal test');
   seen.add(line);out.push({file,title:parents.concat(label.text).join(' '),line,expect_sites:count,condition:guard,parameter_id:null,parameter_origin:null});return;
  }
 }
 ts.forEachChild(n,c=>visit(c,parents,guard));
}
visit(sf,[],null);if(seen.size!==want.size)throw Error('incomplete pinned source domain');
process.stdout.write(JSON.stringify(out));
