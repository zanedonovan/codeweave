'use strict';
// Literal original AST only; counts a loop declaration once and each observed name separately.
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const table={'strip-comments':[13,20,31,37,44,52,58,68,76,83,91,99,106,114,122,130,137],'strip-cstyle-differential':[91,94,99,120],extraction:[4410,4420,4430,4440,4449,6294]};
const inputs=JSON.parse(fs.readFileSync(0,'utf8')),out=[];
for(const [f,source] of Object.entries(inputs)){
 const ast=ts.createSourceFile(f,source,ts.ScriptTarget.Latest,true);
 if(ast.parseDiagnostics.length)throw Error('invalid source');
 const rows=new Set(table[f]),ln=n=>ast.getLineAndCharacterOfPosition(n.getStart(ast)).line+1;
 function visit(n){
  if(ts.isCallExpression(n)&&n.expression.getText(ast)==='it'&&rows.has(ln(n))){
   const [title,fn]=n.arguments;let e=0;function count(x){if(ts.isCallExpression(x)&&x.expression.getText(ast)==='expect')e++;ts.forEachChild(x,count)}count(fn);
   const desc=[];let loop;
   for(let p=n.parent;p;p=p.parent){
    if(ts.isForOfStatement(p))loop=p;
    if(ts.isCallExpression(p)&&p.expression.getText(ast)==='describe')desc.unshift(p.arguments[0].text);
   }
   const add=(name,parameter_origin=null)=>out.push({file:f+'.test.ts',line:ln(n),title:desc.concat(name).join(' '),expect_sites:e,parameter_id:parameter_origin?.name??null,parameter_origin});
   if(ts.isStringLiteral(title))add(title.text);
   else{
    if(f!=='strip-cstyle-differential'||!loop||loop.expression.getText(ast)!=='FIXTURES'||loop.initializer.getText(ast)!=='const [name, src]'||!ts.isTemplateExpression(title)||title.templateSpans.length!==1||title.templateSpans[0].expression.getText(ast)!=='name')throw Error('unrecognized expansion');
    const arr=ast.statements.filter(ts.isVariableStatement).flatMap(s=>Array.from(s.declarationList.declarations)).filter(d=>d.name.getText(ast)==='FIXTURES');
    if(arr.length!==1||!(arr[0].parent.flags & ts.NodeFlags.Const)||!ts.isArrayLiteralExpression(arr[0].initializer))throw Error('bad table');
    for(const [index,row] of arr[0].initializer.elements.entries()){
     if(!ts.isArrayLiteralExpression(row)||row.elements.length!==2||!row.elements.every(ts.isStringLiteral))throw Error('nonliteral fixture');
     const name=row.elements[0].text;add(title.head.text+name+title.templateSpans[0].literal.text,{binding:'FIXTURES',index,line:ln(row),name});
    }
   }
   rows.delete(ln(n));
  }
  ts.forEachChild(n,visit);
 }
 visit(ast);if(rows.size)throw Error('missing declaration');
}
process.stdout.write(JSON.stringify(out));
