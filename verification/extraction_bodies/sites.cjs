// Derive the entire manifest from pinned *blob bytes*, not from passing runtime rows.
const {createRequire}=require('node:module'), fs=require('node:fs'), path=require('node:path');
const ts=createRequire(path.join(path.resolve(process.argv[2]),'package.json'))('typescript');
const inputs=JSON.parse(fs.readFileSync(0,'utf8'));
const out=[];
for(const [file,{source,groups}] of Object.entries(inputs)){
  const sf=ts.createSourceFile(file, source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
  const seen=new Set(), expected=new Set(groups);
  const fail=(n,why)=>{throw Error(file+':'+(sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1)+' '+why)};
  const literal=n=>n && ts.isStringLiteralLike(n) ? n.text:null;
  function inGroup(n,group){
    if(ts.isCallExpression(n)){
      const expr=n.expression.getText(sf);
      if(expr==='it'||expr==='test'){
        const title=literal(n.arguments[0]);if(!title)fail(n,'dynamic test');
        const body=n.arguments[1];if(!body)fail(n,'no body');
        let sites=0;
        function predicates(child){
          if(ts.isCallExpression(child) && ts.isIdentifier(child.expression) && child.expression.text==='expect')sites++;
          ts.forEachChild(child,predicates);
        }
        predicates(body);
        if(!sites)fail(n,'no static expect sites');
        out.push({file,title:group+' '+title,line:sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1,expect_sites:sites});
        return;
      }
      if(/^(it|test|describe)(\.|$)/.test(expr))fail(n,'additional dynamic test/group selector');
    }
    ts.forEachChild(n,child=>inGroup(child,group));
  }
  for(const statement of sf.statements){
    const c=statement.expression;
    if(!c||!ts.isCallExpression(c)||c.expression.getText(sf)!=='describe')continue;
    const g=literal(c.arguments[0]);if(!expected.has(g))continue;
    if(seen.has(g))fail(c,'duplicate group');seen.add(g);
    inGroup(c.arguments[1],g);
  }
  if(seen.size!==expected.size)throw Error('missing describe in '+file);
}
process.stdout.write(JSON.stringify(out));
