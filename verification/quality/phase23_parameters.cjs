// Source-only census for the three scoped Vitest for-of declarations; never run the fixtures.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const ts = require(require.resolve('typescript', {paths:[path.resolve(process.argv[2])]}));
const {file,source,lines} = JSON.parse(fs.readFileSync(0,'utf8'));
const sf=ts.createSourceFile(file, source, ts.ScriptTarget.Latest, true, ts.ScriptKind.TS);
const pos=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
function must(v, reason){if(!v) throw Error(reason);}
const selected=new Set(lines), seen=new Set(), result=[];
must(!sf.parseDiagnostics.length && selected.size===lines.length,'invalid source or repeated selector');
function property(row,key){
  const found=row.properties.filter(x=>ts.isPropertyAssignment(x)&&x.name.getText(sf)===key);
  must(found.length===1,'invalid literal command row');return found[0].initializer;
}
function inspect(n){
  if(!ts.isCallExpression(n)||n.expression.getText(sf)!=='it'||!selected.has(pos(n)))return;
  const [title,callback]=n.arguments;
  must(!seen.has(pos(n))&&ts.isTemplateExpression(title)&&title.templateSpans.length===1&&ts.isArrowFunction(callback),'unsupported title or body');
  let parent=n.parent;while(parent&&!ts.isForOfStatement(parent))parent=parent.parent;
  must(parent&&ts.isBlock(parent.statement)&&parent.statement.statements.length===1&&parent.statement.statements[0]===n.parent,'unrecognized iteration');
  const groups=[];for(let p=n.parent;p;p=p.parent)if(ts.isCallExpression(p)&&p.expression.getText(sf).startsWith('describe')){
    must(p.expression.getText(sf)==='describe'&&ts.isStringLiteral(p.arguments[0]),'unsupported describe');groups.unshift(p.arguments[0].text);
  }
  must(groups.length>0,'missing suite');
  const slot=title.templateSpans[0].expression.getText(sf);
  let entries,binding,expected;
  if(file==='cli-repo-flag.test.ts'&&[81,96].includes(pos(n))){
    binding='READ_COMMANDS';expected=['query','callers','callees','impact','files','node','affected'];
    must(parent.expression.getText(sf)===binding&&slot==='name'&&
      parent.initializer.getText(sf)===(pos(n)===81?'const { name }':'const { name, args }'),'wrong command binding');
    const ds=sf.statements.filter(ts.isVariableStatement).flatMap(x=>Array.from(x.declarationList.declarations)).filter(x=>x.name.getText(sf)===binding);
    must(ds.length===1&&(ds[0].parent.flags & ts.NodeFlags.Const)&&ds[0].end<parent.pos+1&&ts.isArrayLiteralExpression(ds[0].initializer),'ambiguous command table');
    entries=ds[0].initializer.elements.map(row=>{
      must(ts.isObjectLiteralExpression(row)&&row.properties.length===2,'nonliteral command');
      const name=property(row,'name'),args=property(row,'args');
      must(ts.isStringLiteral(name)&&ts.isArrayLiteralExpression(args)&&args.elements.length>0&&args.elements.every(ts.isStringLiteral)&&args.elements[0].text===name.text,'unbound command argv');
      return {id:name.text,line:pos(row)};
    });
  }else if(file==='cli-version.test.ts'&&pos(n)===44){
    binding='spelling';expected=['version','-v','-version','--version','-V'];
    must(slot===binding&&parent.initializer.getText(sf)==='const spelling'&&ts.isArrayLiteralExpression(parent.expression)&&parent.expression.elements.every(ts.isStringLiteral),'wrong version spellings');
    entries=parent.expression.elements.map(x=>({id:x.text,line:pos(x)}));
  }else throw Error('out-of-scope parameter source');
  must(JSON.stringify(entries.map(e=>e.id))===JSON.stringify(expected),'literal variants changed');
  let expect_sites=0;function count(x){if(ts.isCallExpression(x)&&x.expression.getText(sf)==='expect')expect_sites++;ts.forEachChild(x,count);}
  count(callback);must(expect_sites>0,'no original expect site');seen.add(pos(n));
  entries.forEach(({id,line},index)=>result.push({file,line:pos(n),title:groups.concat(title.head.text+id+title.templateSpans[0].literal.text).join(' '),expect_sites,condition:null,parameter_id:id,parameter_origin:{binding,line,index}}));
}
function visit(n){inspect(n);ts.forEachChild(n,visit);}
visit(sf);must(seen.size===selected.size&&new Set(result.map(x=>x.title)).size===result.length,'incomplete or duplicate parameter selection');
process.stdout.write(JSON.stringify(result));
