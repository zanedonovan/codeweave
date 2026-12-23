// Expand only the pinned Vitest literal forms; this utility does not execute suites.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const ts = require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length) throw Error('unparseable fixture');
const pos=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
function must(v,err){if(!v)throw Error(err);}
const requested=new Set(lines), seen=new Set(), out=[];
function add(n,leaf,body,id,origin){
 const parents=[];for(let p=n.parent;p;p=p.parent)if(ts.isCallExpression(p)&&p.expression.getText(sf).startsWith('describe')){
  must(p.expression.getText(sf)==='describe'&&ts.isStringLiteral(p.arguments[0]),'unsupported outer describe');
  parents.unshift(p.arguments[0].text);
 }
 must(ts.isArrowFunction(body),'not a test callback');
 let expect_sites=0;function count(x){if(ts.isCallExpression(x)&&x.expression.getText(sf)==='expect')expect_sites++;ts.forEachChild(x,count);}
 count(body);must(expect_sites===1,'unexpected assertion cardinality');
 out.push({file,line:pos(n),title:parents.concat(leaf).join(' '),expect_sites,condition:null,parameter_id:id,parameter_origin:origin});
}
function visit(n) {
 if(ts.isCallExpression(n)&&requested.has(pos(n))){
  const ex=n.expression;
  if(file==='foundation.test.ts'&&pos(n)===475&&ts.isCallExpression(ex)&&ex.expression.getText(sf)==='it.each'){
   must(!seen.has(475)&&n.arguments.length===2&&ts.isStringLiteral(n.arguments[0])&&ex.arguments.length===1&&ts.isArrayLiteralExpression(ex.arguments[0]),'unexpected each shape');seen.add(475);
   const title=n.arguments[0].text;must(title==='falls back to .spannercg for invalid value %j','unexpected format specifier');
   const values=ex.arguments[0].elements;must(values.length===8&&values.every(ts.isStringLiteral),'unexpected literal row');
   values.forEach((v,index)=>add(n,title.replace('%j',JSON.stringify(v.text)),n.arguments[1],v.text,{binding:'it.each',index,line:pos(v)}));
  } else if(file==='strip-cstyle-differential.test.ts'&&[91,94].includes(pos(n))&&ex.getText(sf)==='it'){
   const [title,body]=n.arguments;must(!seen.has(pos(n))&&ts.isTemplateExpression(title)&&title.templateSpans.length===1&&title.templateSpans[0].expression.getText(sf)==='name','unknown fixture title');
   let loop=n.parent;while(loop&&!ts.isForOfStatement(loop))loop=loop.parent;
   must(loop&&loop.initializer.getText(sf)==='const [name, src]'&&loop.expression.getText(sf)==='FIXTURES','unknown fixture loop');
   const decl=sf.statements.filter(ts.isVariableStatement).flatMap(s=>Array.from(s.declarationList.declarations)).filter(d=>d.name.getText(sf)==='FIXTURES');
   must(decl.length===1&&(decl[0].parent.flags&ts.NodeFlags.Const)&&ts.isArrayLiteralExpression(decl[0].initializer)&&decl[0].end<loop.pos,'unbound table');
   const rows=decl[0].initializer.elements;must(rows.length===22,'wrong fixture size');seen.add(pos(n));
   rows.forEach((row,index)=>{must(ts.isArrayLiteralExpression(row)&&row.elements.length===2&&row.elements.every(ts.isStringLiteral),'not a literal fixture');
    const name=row.elements[0].text;add(n,title.head.text+name+title.templateSpans[0].literal.text,body,name,{binding:'FIXTURES',index,line:pos(row)});
   });
  }
 }
 ts.forEachChild(n,visit);
}
visit(sf);must(seen.size===requested.size&&new Set(out.map(x=>x.title)).size===out.length,'missing or repeated selected title');
process.stdout.write(JSON.stringify(out));
