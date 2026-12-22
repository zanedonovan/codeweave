// Take exact text from the pinned original's literal test fixtures.
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const sf=ts.createSourceFile('resolution.test.ts',fs.readFileSync(0,'utf8'),ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('parse failure');const r={};
function scan(n,body){
 if(ts.isCallExpression(n)&&n.expression.getText(sf)==='it')body=sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
 if([2610,2683].includes(body)&&ts.isCallExpression(n)&&n.expression.getText(sf)==='fs.writeFileSync'&&ts.isStringLiteralLike(n.arguments[1])&&n.arguments[1].text.startsWith('package ')){if(r[body])throw Error('multiple original Go source files');r[body]=n.arguments[1].text;}
 if(ts.isObjectLiteralExpression(n)){const row=Object.fromEntries(n.properties.filter(x=>ts.isPropertyAssignment(x)&&ts.isStringLiteralLike(x.initializer)).map(x=>[x.name.getText(sf),x.initializer.text]));if(row.lang==='C# (var x = new T)')r.csharp=row.src;}
 ts.forEachChild(n,c=>scan(c,body));
}
scan(sf);if(!r[2610]||!r[2683]||!r.csharp)throw Error('incomplete original inputs');process.stdout.write(JSON.stringify(r));
