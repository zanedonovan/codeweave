'use strict';
// Static literal source identity only; no original gated suite execution.
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto'),cp=require('node:child_process'),assert=require('node:assert/strict');
const [up,out]=process.argv.slice(2),pin='0be8aa41994daa80a3f2262bed4c6ff12dc4494b',file='__tests__/spanner-store.test.ts';
const sha=b=>crypto.createHash('sha256').update(b).digest('hex');
assert.equal(cp.execFileSync('git',['-C',up,'rev-parse','HEAD'],{encoding:'utf8'}).trim(),pin);
const source=cp.execFileSync('git',['-C',up,'show',pin+':'+file]);
assert.equal(sha(source),'01f29d2b62c261f143d6910809c8d371b6e0f73dc3f5c58c20839108cd78a19e');
const ts=require(path.join(up,'node_modules/typescript'));const sf=ts.createSourceFile(file,source.toString('utf8'),ts.ScriptTarget.Latest,true);
assert.equal(sf.parseDiagnostics.length,0);
const lines=new Map([[186,2],[192,6],[202,4],[215,5],[235,4],[251,2],[264,1],[272,6],[307,2],[314,7],[369,6],[389,4],[403,5],[466,8]]);
const fixturePins={'src/base.ts':[139,'6187d2d1b7ab0d7e1bdb714f397190dc8ee68f1b72f2d00c60b8a6677ec6e45f'],'src/worker.ts':[219,'5e3ca1c82ce68d272a657e075288d4059317c418432b9bdc34ab4c5608cabda0'],'src/main.ts':[120,'165175f7f600b7da8430fb5b7b2fad420125927e81613ec7c975f14709377301']};
const cases=[],fixtures={};
function visit(n) {
 if(ts.isCallExpression(n)&&ts.isIdentifier(n.expression)&&n.expression.text==='it'&&ts.isStringLiteral(n.arguments[0])){
  const line=sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
  if(lines.has(line)){
   let count=0;function countAt(a){if(ts.isCallExpression(a)&&ts.isIdentifier(a.expression)&&a.expression.text==='expect')count++;ts.forEachChild(a,countAt);}
   countAt(n.arguments[1]);assert.equal(count,lines.get(line));cases.push({file,line,title:n.arguments[0].text,expect_sites:count});
  }
 }
 if(ts.isCallExpression(n)&&n.expression.getText(sf)==='fs.writeFileSync'&&n.arguments.length===2){
  const [a,b]=n.arguments;
  if(ts.isCallExpression(a)&&a.expression.getText(sf)==='path.join'&&a.arguments.length===3&&a.arguments[0].getText(sf)==='tmpDir'&&ts.isStringLiteral(a.arguments[1])&&a.arguments[1].text==='src'&&ts.isStringLiteral(a.arguments[2])){
   const k='src/'+a.arguments[2].text;
   if(k in fixturePins){assert(ts.isNoSubstitutionTemplateLiteral(b));assert(!(k in fixtures));const text=b.text,raw=Buffer.from(text);assert.deepEqual([raw.length,sha(raw)],fixturePins[k]);fixtures[k]={text,bytes:raw.length,sha256:sha(raw),literalStartLine:sf.getLineAndCharacterOfPosition(b.getStart(sf)).line+1};}
  }
 }
 ts.forEachChild(n,visit);
}
visit(sf);assert.deepEqual(cases.map(r=>r.line),[...lines.keys()]);assert.equal(cases.reduce((v,r)=>v+r.expect_sites,0),62);assert.deepEqual(Object.keys(fixtures).sort(),Object.keys(fixturePins).sort());
fs.writeFileSync(out,JSON.stringify({upstream:pin,source_sha256:sha(source),typescript:ts.version,cases,fixtures,original_provider_bodies_executed:0,planned_static_declarations:14,planned_expect_sites:62},null,2)+'\n',{flag:'wx'});
