const fs=require("node:fs"),p=require("node:path"),up=p.resolve(process.argv[2]);
const ts=require(require.resolve("typescript",{paths:[up]})),src=fs.readFileSync(0,"utf8");
const root=ts.createSourceFile("resolution.test.ts",src,ts.ScriptTarget.Latest,true),out={};
if(root.parseDiagnostics.length)throw Error("unparseable original");
function visit(n,site){
 if(ts.isCallExpression(n)&&n.expression.getText(root)==="it")site=root.getLineAndCharacterOfPosition(n.getStart(root)).line+1;
 if([1610,1716].includes(site)&&ts.isCallExpression(n)&&n.expression.getText(root)==="fs.writeFileSync"){
 const a=n.arguments[0],source=n.arguments[1];
 if(!ts.isCallExpression(a)||a.expression.getText(root)!=="path.join"||!ts.isStringLiteralLike(a.arguments[1])||!ts.isStringLiteralLike(a.arguments[2])||!ts.isStringLiteralLike(source))throw Error("not literal");
 const path=a.arguments[1].text+"/"+a.arguments[2].text;(out[site]??={})[path]=source.text;
 }
 ts.forEachChild(n,c=>visit(c,site));
}visit(root);if(Object.keys(out).length!==2||!Object.values(out).every(v=>Object.keys(v).length===2))throw Error("incomplete");process.stdout.write(JSON.stringify(out));
