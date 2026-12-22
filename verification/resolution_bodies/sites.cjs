/* Select complete, statically named describe blocks; no fixture execution here. */
const fs = require('node:fs'),path = require('node:path');
const root=path.resolve(process.argv[2]);
const ts=require(require.resolve('typescript',{paths:[root]}));
const sf=ts.createSourceFile('resolution.test.ts',fs.readFileSync(path.join(root,'__tests__/resolution.test.ts'),'utf8'),ts.ScriptTarget.Latest,true);
const groups=[],cases=[];
const selected = /^(tsconfig path aliases|re-export chain following|Nix path import resolution|.*chained.*(?:factory|call|message)|Chained call resolves a method on a supertype|C\+\+ explicit operator-call resolution)/i;
function base(n){
 while(n && (ts.isCallExpression(n)||ts.isPropertyAccessExpression(n)||ts.isTaggedTemplateExpression(n)))
    n=ts.isTaggedTemplateExpression(n)?n.tag:n.expression;
 return n&&ts.isIdentifier(n)?n.text:'';
}
function visit(node,stack=[]) {
  if(ts.isCallExpression(node)&&stack.length>=2&&groups.includes(stack[1])){
    const bare=base(node.expression),form=node.expression.getText(sf);
    if(bare==='describe'||bare==='suite')throw Error('nested selection requires an explicit runner mapping');
    if((bare==='it'||bare==='test')&&(form!=='it'||!ts.isStringLiteralLike(node.arguments[0])))throw Error('untracked dynamic/skipped/modified test');
  }
  if(ts.isCallExpression(node)&&node.expression.getText(sf)==='describe'&&ts.isStringLiteralLike(node.arguments[0])){
    const label=node.arguments[0].text;stack=[...stack,label];
    if(stack.length===2&&stack[0]==='Resolution Module'&&selected.test(label))groups.push(label);
  }
  if(ts.isCallExpression(node)&&node.expression.getText(sf)==='it'&&stack.length===2&&groups.includes(stack[1])){
    if(!ts.isStringLiteralLike(node.arguments[0]))throw Error('untracked dynamic test');
    const t=node.arguments[0].text;
    cases.push({group:stack[1],test:t,title:[...stack,t].join(' '),file:'resolution.test.ts',line:sf.getLineAndCharacterOfPosition(node.getStart(sf)).line+1});
  }
  ts.forEachChild(node,n=>visit(n,stack));
}
visit(sf);process.stdout.write(JSON.stringify({groups,cases}));
