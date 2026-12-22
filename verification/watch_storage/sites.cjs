// Identify selected leaves, including the actual upstream Node feature guard (never remove it).
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
let all=[];
for(const [file,x] of Object.entries(JSON.parse(fs.readFileSync(0,'utf8')))){
  const sf=ts.createSourceFile(file,x.source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
  const groups=new Map(Object.entries(x.groups)), seen=new Set();
  function walk(n,ancestors,selected){
    if(ts.isCallExpression(n)){
      const expr=n.expression.getText(sf),[title,body]=n.arguments;
      if((expr==='describe'||expr==='describe.skipIf(!nodeSqliteAvailable)') && title&&ts.isStringLiteralLike(title)){
        const names=[...ancestors,title.text],name=names.join(' ');
        if(groups.has(name))seen.add(name);
        return walk(body,names,selected||groups.has(name));
      }
      if(selected && ['it','test'].includes(expr)){
        if(!title||!ts.isStringLiteralLike(title))throw Error('nonliteral original title');
        let sites=0;
        function count(k){if(ts.isCallExpression(k)&&k.expression.getText(sf)==='expect')sites++;ts.forEachChild(k,count)}
        count(body);if(!sites)throw Error('no original assertions');
        all.push({file,title:[...ancestors,title.text].join(' '),line:sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1,expect_sites:sites});return;
      }
      if(selected && /^(it|test|describe)(\.|$)/.test(expr))throw Error('unapproved nested case '+expr);
    }
    ts.forEachChild(n,c=>walk(c,ancestors,selected));
  }
  walk(sf,[],false);
  for(const [name,count] of groups)if(!seen.has(name)||all.filter(c=>c.file===file&&c.title.startsWith(name+' ')).length!==count)throw Error('incomplete '+name);
}
process.stdout.write(JSON.stringify(all));
