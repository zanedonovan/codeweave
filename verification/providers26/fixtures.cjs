// Extract only literal file writes within the exact pinned original bodies.
const fs=require("node:fs"),path=require("node:path"),up=path.resolve(process.argv[2]);
const ts=require(require.resolve("typescript",{paths:[up]})),src=fs.readFileSync(0,"utf8");
const root=ts.createSourceFile("extraction.test.ts",src,ts.ScriptTarget.Latest,true),want=new Map([[5193,3],[5272,2],[5738,2],[6224,3],[8911,3]]),out={};
if(root.parseDiagnostics.length)throw Error("unparseable original");
function literal(n,vars){
 if(ts.isStringLiteralLike(n))return n.text;
 if(ts.isIdentifier(n)&&vars.has(n.text))return vars.get(n.text);
 if(ts.isCallExpression(n)&&n.expression.getText(root)==="path.join")return n.arguments.map(a=>literal(a,vars)).filter(Boolean).join("/");
 throw Error("nonliteral pathname");
}
function fixture(n){
 const vars=new Map([["tempDir",""],["dir",""]]),files={};
 function scan(x){
  if(ts.isVariableDeclaration(x)&&x.initializer){try{vars.set(x.name.getText(root),literal(x.initializer,vars))}catch{}}
  if(ts.isCallExpression(x)&&x.expression.getText(root)==="fs.writeFileSync"){
    const [where,body]=x.arguments;
    const p=literal(where,vars);if(!p||p.startsWith("/")||p.includes("..")||!ts.isStringLiteralLike(body)||files[p])throw Error("unsupported fixture write "+p);
    files[p]=body.text;
  }
  ts.forEachChild(x,scan);
 }
 scan(n);return files;
}
function walk(n){
 if(ts.isCallExpression(n)&&n.expression.getText(root)==="it"){
 const line=root.getLineAndCharacterOfPosition(n.getStart(root)).line+1;
 if(want.has(line)){const f=fixture(n.arguments[1]);if(Object.keys(f).length!==want.get(line))throw Error("incorrect fixture "+line);out[line]=f;}
 }
 ts.forEachChild(n,walk);
}
walk(root);if(Object.keys(out).length!==want.size)throw Error("incomplete");process.stdout.write(JSON.stringify(out));
