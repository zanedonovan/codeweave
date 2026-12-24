// The one original actual local bind-failure body (POSIX guard), not its
// Windows/fake-exit helpers. Validate exact source declaration and count.
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source}=JSON.parse(fs.readFileSync(0,'utf8'));
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('invalid pinned source');
const entries=[];
function visit(n,parents){
 if(ts.isCallExpression(n)){
  const name=n.expression.getText(sf),[label,body]=n.arguments;
  if(name==='describe'&&ts.isStringLiteral(label)&&ts.isArrowFunction(body)){
   visit(body,[...parents,label.text]);return;
  }
  if(name==="it.runIf(process.platform !== 'win32')"){
   if(!ts.isStringLiteral(label)||!ts.isArrowFunction(body)||parents.length!==1)throw Error('unexpected bind case');
   const line=sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
   let count=0;function ex(x){if(ts.isCallExpression(x)&&x.expression.getText(sf)==='expect')count++;ts.forEachChild(x,ex);}
   ex(body);
   entries.push({file,line,title:[...parents,label.text].join(' '),expect_sites:count,condition:'posix',parameter_id:null,parameter_origin:null});return;
  }
 }
 ts.forEachChild(n,c=>visit(c,parents));
}
visit(sf,[]);
if(entries.length!==1||entries[0].line!==40||entries[0].expect_sites!==4)throw Error('wrong bind body');
process.stdout.write(JSON.stringify(entries));
