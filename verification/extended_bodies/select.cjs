// Derive all body identities from pinned TypeScript AST; no expected-answer table.
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const result=[];
for(const [file,{source,groups}] of Object.entries(JSON.parse(fs.readFileSync(0,'utf8')))){
  const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
  const seen=new Set(), wanted=new Set(groups);
  const isLiteral=n=>n && ts.isStringLiteralLike(n);
  function visit(n,parents,inside){
    if(ts.isCallExpression(n)){
      const expr=n.expression.getText(sf),arg=n.arguments[0];
      if(expr==='describe' && isLiteral(arg)){
        const names=[...parents,arg.text], group=names.join(' ');
        if(wanted.has(group))seen.add(group);
        visit(n.arguments[1],names,inside || wanted.has(group));return;
      }
      if(inside && ['it','test'].includes(expr)){
        if(!isLiteral(arg))throw Error('no static test title');
        let sites=0;
        function predicates(x){if(ts.isCallExpression(x) && ts.isIdentifier(x.expression) && x.expression.text==='expect')sites++; ts.forEachChild(x,predicates)}
        predicates(n.arguments[1]);if(sites===0)throw Error('no static expect sites: '+arg.text);
        result.push({file,title:[...parents,arg.text].join(' '),line:sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1,expect_sites:sites});return;
      }
      if(inside && /^(it|test|describe)(\.|$)/.test(expr))throw Error('unsupported dynamic case/group '+expr);
    }
    ts.forEachChild(n,c=>visit(c,parents,inside));
  }
  visit(sf,[],false);
  if(seen.size!==wanted.size)throw Error('unknown group: '+[...wanted].filter(v=>!seen.has(v)));
}
process.stdout.write(JSON.stringify(result));
