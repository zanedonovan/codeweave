// Fixed source-site inventory. Recognize only the conditional actually present in this suite.
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const out=[];
for(const [file,source] of Object.entries(JSON.parse(fs.readFileSync(0,'utf8')))){
 const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true);
 function walk(n,groups){
  if(ts.isCallExpression(n)){
   const fn=n.expression.getText(sf),[label,body]=n.arguments;
   if(fn==='describe'){ if(!ts.isStringLiteral(label))throw Error('dynamic describe');walk(body,[...groups,label.text]);return; }
   if(fn==='it'||fn==="it.runIf(process.platform !== 'win32')"){
    if(!ts.isStringLiteralLike(label)||!ts.isArrowFunction(body)||!groups.length)throw Error('unexpected test');
    let count=0;function ex(node){if(ts.isCallExpression(node)&&node.expression.getText(sf)==='expect')count++;ts.forEachChild(node,ex)}ex(body);
    out.push({file,title:groups.concat(label.text).join(' '),line:sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1,expect_sites:count,condition:fn==='it'?null:'POSIX'});return;
   }
  }
  ts.forEachChild(n,c=>walk(c,groups));
 }
 walk(sf,[]);
}
process.stdout.write(JSON.stringify(out));
