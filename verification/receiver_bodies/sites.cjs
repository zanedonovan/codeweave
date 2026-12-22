// Expand only the three pinned arrays of object literals and exact c.lang title expressions.
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const sf=ts.createSourceFile('resolution.test.ts',fs.readFileSync(0,'utf8'),ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('parse failure');
const groups=new Set(['Local-variable receiver-type inference (#1108)','Literal receivers and nested-local scope (#1230)','Go field-chain receiver calls (#1276)','Imported singleton instance-method calls (#1292)']);
const line=n=>1+sf.getLineAndCharacterOfPosition(n.getStart(sf)).line;
const rows=[];
function select(n,parents,arrays=new Map(),table){
 if(ts.isCallExpression(n)&&ts.isIdentifier(n.expression)){
  const [a,b]=n.arguments;
  if(n.expression.text==='describe'&&ts.isStringLiteralLike(a)){select(b,[...parents,a.text],new Map());return;}
  if(n.expression.text==='it'&&groups.has(parents[1])){
   let hits=0;function count(x){if(ts.isCallExpression(x)&&x.expression.getText(sf)==='expect')hits++;ts.forEachChild(x,count);}count(b);
   if(!hits||parents.length!==2)throw Error('unknown original body shape');
   function emit(t,r){rows.push({file:sf.fileName,line:line(n),title:[...parents,t].join(' '),parameter_id:r?.lang??null,parameter_origin:r?{binding:table.name,index:r.i,line:r.at}:null,expect_sites:hits})}
   if(ts.isStringLiteralLike(a)&&!table)emit(a.text);
   else if(ts.isTemplateExpression(a)&&a.templateSpans.length===1&&a.templateSpans[0].expression.getText(sf)==='c.lang'&&table)
    for(const r of table.values)emit(a.head.text+r.lang+a.templateSpans[0].literal.text,r);
   else throw Error('unsupported title');
   return;
  }
 }
 if(groups.has(parents[1])&&ts.isVariableDeclaration(n)&&ts.isArrayLiteralExpression(n.initializer??{})){
  if(!['cases','typedParamCases','pascalMethodCases'].includes(n.name.text))throw Error('unknown data table');
  arrays.set(n.name.text,n.initializer.elements.map((x,i)=>{
   if(!ts.isObjectLiteralExpression(x))throw Error('nonliteral original table');
   const p=x.properties.find(p=>ts.isPropertyAssignment(p)&&p.name.getText(sf)==='lang');
   if(!p||!ts.isStringLiteralLike(p.initializer))throw Error('unsupported lang');
   return {i,lang:p.initializer.text,at:line(x)};
  }));
 }
 if(groups.has(parents[1])&&ts.isForOfStatement(n)){
  const name=n.expression.getText(sf),values=arrays.get(name);if(!values||n.initializer.getText(sf)!=='const c')throw Error('unsupported loop');
  select(n.statement,parents,arrays,{name,values});return;
 }
 ts.forEachChild(n,c=>select(c,parents,arrays,table));
}
select(sf,[]);process.stdout.write(JSON.stringify(rows));
