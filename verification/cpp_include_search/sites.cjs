// Pick the one pinned literal describe; reject dynamic, nested and empty cases in it.
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const sf=ts.createSourceFile('resolution.test.ts',fs.readFileSync(0,'utf8'),ts.ScriptTarget.Latest,true),rows=[];
function walk(n,groups=[]){
 if(ts.isCallExpression(n)){
  const form=n.expression.getText(sf),arg=n.arguments[0],selected=groups.join('/')==='Resolution Module/C/C++ Import Resolution';
  if(form==='describe'&&ts.isStringLiteralLike(arg)){
   if(selected)throw Error('nested group');walk(n.arguments[1],[...groups,arg.text]);return;
  }
  if(selected && /^(?:it|test)(?:\.|\(|$)/.test(form)){
   if(form!=='it'||!ts.isStringLiteralLike(arg))throw Error('modified case');
   let count=0;function sites(a){if(ts.isCallExpression(a)&&a.expression.getText(sf)==='expect')count++;ts.forEachChild(a,sites);}sites(n.arguments[1]);if(!count)throw Error('empty case');
   rows.push({file:'resolution.test.ts',title:[...groups,arg.text].join(' '),line:sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1,expect_sites:count});return;
  }
 }
 ts.forEachChild(n,c=>walk(c,groups));
}
walk(sf);process.stdout.write(JSON.stringify(rows));
