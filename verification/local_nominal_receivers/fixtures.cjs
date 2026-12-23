const fs=require("node:fs"),path=require("node:path"),up=path.resolve(process.argv[2]);
const ts=require(require.resolve("typescript",{paths:[up]})),src=fs.readFileSync(0,"utf8");
const root=ts.createSourceFile("resolution.test.ts",src,ts.ScriptTarget.Latest,true),want=new Set(["Python (= T())","Rust (let x = T{})","Rust (fn f(x: &T))","C# (var x = new T)","Java (T x = new T)"]),out={};
if(root.parseDiagnostics.length)throw Error("unparseable original");
function visit(n){if(ts.isObjectLiteralExpression(n)){const m=Object.fromEntries(n.properties.filter(x=>ts.isPropertyAssignment(x)&&ts.isStringLiteralLike(x.initializer)).map(x=>[x.name.getText(root),x.initializer.text]));if(m.src&&want.has(m.lang)){if(out[m.lang])throw Error("duplicate");out[m.lang]={src:m.src,file:m.file,origin:root.getLineAndCharacterOfPosition(n.getStart(root)).line+1};}}
ts.forEachChild(n,visit);}
visit(root);if(Object.keys(out).length!==want.size)throw Error("incomplete");process.stdout.write(JSON.stringify(out));
