// Dev-only provenance checker for examples under the original upstream test's MIT license.
const fs=require("node:fs"),path=require("node:path"),hash=require("node:crypto");
const root=path.resolve(process.argv[2]),dir=path.resolve(process.argv[3]),out=process.argv[4],ts=require(path.join(root,"node_modules/typescript"));
const test="__tests__/extraction.test.ts",source=fs.readFileSync(path.join(root,test),"utf8"),file=ts.createSourceFile("extraction.test.ts",source,ts.ScriptTarget.Latest,true),counts={},fixtures=[];
function visit(n,lang) {
 if(ts.isCallExpression(n)&&n.expression.getText(file)==="describe"&&ts.isStringLiteral(n.arguments[0])){
  const d=n.arguments[0].text;
  if(d==="Solidity Extraction")lang="sol";if(d==="Objective-C Extraction"||d.startsWith("Objective-C messages"))lang="m";
  if(d.startsWith("Pascal / Delphi Extraction")||d.startsWith("Delphi form code-behind pairing"))lang="pas";
  if(d.startsWith("COBOL Extraction"))lang="cbl";if(d.startsWith("VB.NET Extraction"))lang="vb";
 }
 if(lang&&ts.isNoSubstitutionTemplateLiteral(n)&&n.text.includes("\n")){
  const i=counts[lang]=(counts[lang]??0)+1;
  let ext=(lang==="pas"&&[2,3].includes(i))?"dpr":(lang==="pas"&&i===21)?"dfm":lang;
  const name="Upstream"+String(i).padStart(2,"0")+"."+ext;
  const fixed=lang==="cbl"&&n.parent.expression?.getText(file)==="FIXED";
  const decoded=fixed?n.text.split("\n").map(l=>l?"       "+l:"").join("\n"):n.text;
  const actual=fs.readFileSync(path.join(dir,name),"utf8");if(actual!==decoded)throw Error(name+": source no longer matches pinned TS literal");
  fixtures.push({name,source:test,firstLine:file.getLineAndCharacterOfPosition(n.getStart(file)).line+1,lastLine:file.getLineAndCharacterOfPosition(n.getEnd()).line+1,transform:fixed?"evaluate FIXED() exactly as in the original":"decode original TS template literal",sha256:hash.createHash("sha256").update(actual).digest("hex")});
 }
 ts.forEachChild(n,c=>visit(c,lang));
}
visit(file,"");if(fixtures.length!==43)throw Error("expected 43 source-linked examples");fs.writeFileSync(out,JSON.stringify({revision:"0be8aa41994daa80a3f2262bed4c6ff12dc4494b",license:"MIT",fixtures},null,2)+"\n");
