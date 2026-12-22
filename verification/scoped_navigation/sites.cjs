// Fixed suite AST, including all seven invocations generated from the literal for-of array.
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const result=[];
for(const [file,src] of Object.entries(JSON.parse(fs.readFileSync(0,'utf8')))){
 const sf=ts.createSourceFile(file,src,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
 function visit(n,parents,slot){
  if(ts.isForOfStatement(n)){
   const d=n.initializer.declarations?.[0];
   if(d?.name?.text==='rootish' && ts.isArrayLiteralExpression(n.expression)){
    for(const a of n.expression.elements){
     if(!ts.isStringLiteral(a))throw Error('unknown path fixture');
     visit(n.statement,parents,{rootish:a.text})
    }return;
   }
  }
  if(ts.isCallExpression(n)){
   const fn=n.expression.getText(sf),arg=n.arguments[0];
   if(fn==='describe'){
    if(!ts.isStringLiteralLike(arg))throw Error('unknown group');
    visit(n.arguments[1],[...parents,arg.text],slot);return;
   }
   if(fn==='it'){
    let title;
    if(ts.isStringLiteralLike(arg))title=arg.text;
    else if(slot && ts.isTemplateExpression(arg) && arg.templateSpans.length===1 && arg.templateSpans[0].expression.getText(sf)==='JSON.stringify(rootish)'){
     title=arg.head.text+JSON.stringify(slot.rootish)+arg.templateSpans[0].literal.text;
    }else throw Error('unknown title');
    let asserts=0;
    function count(x){if(ts.isCallExpression(x)&&ts.isIdentifier(x.expression)&&x.expression.text==='expect')asserts++;ts.forEachChild(x,count);}
    count(n.arguments[1]);if(!asserts)throw Error('empty assertion body');
    result.push({file,title:[...parents,title].join(' '),line:sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1,expect_sites:asserts});
    return;
   }
  } ts.forEachChild(n,c=>visit(c,parents,slot));
 } visit(sf,[],null);
}
process.stdout.write(JSON.stringify(result));
