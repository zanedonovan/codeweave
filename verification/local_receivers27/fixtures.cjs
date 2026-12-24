const fs=require("node:fs"),path=require("node:path"),up=path.resolve(process.argv[2]);
const ts=require(require.resolve("typescript",{paths:[up]})),src=fs.readFileSync(0,"utf8");
const root=ts.createSourceFile("resolution.test.ts",src,ts.ScriptTarget.Latest,true),want=new Map([
["Ruby (x = T.new)",1957],["Dart (var x = T())",1951],["Dart (T f(U x))",2067]
]),out={};
if(root.parseDiagnostics.length)throw Error("unparseable original");
const line=n=>root.getLineAndCharacterOfPosition(n.getStart(root)).line+1;
function visit(n) {
 if(ts.isObjectLiteralExpression(n)) {
  const m=Object.fromEntries(n.properties.filter(x=>ts.isPropertyAssignment(x)&&ts.isStringLiteralLike(x.initializer)).map(x=>[x.name.getText(root),x.initializer.text]));
  if(m.src&&want.has(m.lang)){
   const origin=line(n);if(out[m.lang]||origin!==want.get(m.lang))throw Error("duplicate or moved origin");
   out[m.lang]={src:m.src,file:m.file,origin,line:m.lang==="Dart (T f(U x))"?2074:1970};
  }
 }
 if(ts.isCallExpression(n)&&line(n)===1989&&n.expression.getText(root)==="it"&&n.arguments.length===2){
  if(n.arguments[0].text!=="Ruby: builds receiver.method and keeps Foo.new as an instantiation")throw Error("wrong title");
  let found=[];
  function take(x){if(ts.isCallExpression(x)&&x.expression.getText(root)==="fs.writeFileSync"&&x.arguments.length===2&&ts.isStringLiteralLike(x.arguments[1]))found.push(x.arguments[1].text);ts.forEachChild(x,take);}
  take(n.arguments[1]);if(found.length!==1||out["Ruby literal"])throw Error("wrong literal selection");
  out["Ruby literal"]={src:found[0],file:"svc.rb",origin:1989,line:1989};
 }
 ts.forEachChild(n,visit);
}
visit(root);
if(Object.keys(out).length!==4)throw Error("incomplete");
process.stdout.write(JSON.stringify(out));
