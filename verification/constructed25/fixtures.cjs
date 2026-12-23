const fs=require("node:fs"),path=require("node:path"),up=path.resolve(process.argv[2]);
const ts=require(require.resolve("typescript",{paths:[up]})),src=fs.readFileSync(0,"utf8");
const root=ts.createSourceFile("resolution.test.ts",src,ts.ScriptTarget.Latest,true),want=new Map([
["Kotlin (val x = T())",1943],["Lua (x = T.new(); x:log())",1959],["Lua",2108]
]),out={};
if(root.parseDiagnostics.length)throw Error("unparseable original");
function visit(n){if(ts.isObjectLiteralExpression(n)){const m=Object.fromEntries(n.properties.filter(x=>ts.isPropertyAssignment(x)&&ts.isStringLiteralLike(x.initializer)).map(x=>[x.name.getText(root),x.initializer.text]));if(m.src&&want.has(m.lang)){const origin=root.getLineAndCharacterOfPosition(n.getStart(root)).line+1;if(out[m.lang]||origin!==want.get(m.lang))throw Error("duplicate or moved origin");out[m.lang]={src:m.src,file:m.file,origin};}}
ts.forEachChild(n,visit);}
visit(root);if(Object.keys(out).length!==want.size)throw Error("incomplete");process.stdout.write(JSON.stringify(out));
