// Pinned optional-kernel suites: reconstruct their literal cases without executing them.
'use strict';
const fs=require('node:fs'),path=require('node:path');
const ts=require(require.resolve('typescript',{paths:[path.resolve(process.argv[2])]}));
const {file,source,lines}=JSON.parse(fs.readFileSync(0,'utf8'));
const sf=ts.createSourceFile(file,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
if(sf.parseDiagnostics.length)throw Error('unparseable test source');
const want=new Set(lines);if(want.size!==lines.length)throw Error('duplicate wanted site');
let guards=0,helper=0,helperCount=0;const found=new Set,rows=[],table=new Map;
const line=n=>sf.getLineAndCharacterOfPosition(n.getStart(sf)).line+1;
function count(n,fn){let nCalls=0;function v(x){if(ts.isCallExpression(x)&&x.expression.getText(sf)===fn)nCalls++;ts.forEachChild(x,v)}v(n);return nCalls}
function visit(n) {
  if(ts.isVariableDeclaration(n)&&n.name.getText(sf)==='REAL_SOURCES'&&ts.isArrayLiteralExpression(n.initializer)){
    if(table.has('REAL_SOURCES')||!(n.parent.flags&ts.NodeFlags.Const))throw Error('unknown fixture table');
    table.set('REAL_SOURCES',n.initializer)
  }
  if(ts.isFunctionDeclaration(n)&&n.name?.text==='assertParity'){helper+=count(n,'expect');helperCount++}
  if(ts.isCallExpression(n)){
    let fn=n.expression.getText(sf),args=n.arguments;
    if(fn==='describe.skipIf(!kernelBuilt)')guards++;
    let each=ts.isCallExpression(n.expression)&&n.expression.expression.getText(sf)==='it.each';
    if(fn==='it'||each){
      let l=line(n);if(!want.has(l)||found.has(l)||args.length!==2||!ts.isStringLiteralLike(args[0])||!ts.isArrowFunction(args[1]))throw Error('unknown pinned body');
      found.add(l);let title=args[0].text,parents=[];
      for(let p=n.parent;p;p=p.parent)if(ts.isCallExpression(p)&&p.expression.getText(sf).startsWith('describe'))parents.push(p);
      if(parents.length!==1||parents[0].expression.getText(sf)!=='describe.skipIf(!kernelBuilt)'||!ts.isStringLiteralLike(parents[0].arguments[0]))throw Error('unknown original condition');
      let prefix=parents[0].arguments[0].text,variants=[{leaf:title,parameter_id:null,parameter_origin:null}];
      if(each){
        let a=n.expression.arguments[0],binding='inline';
        if(ts.isAsExpression(a))a=a.expression;
        if(ts.isIdentifier(a)){binding=a.getText(sf);a=table.get(binding)}
        if(!a||!ts.isArrayLiteralExpression(a)||title.split('%s').length!==2)throw Error('unrecognized source parameter table');
        variants=Array.from(a.elements).map((row,index)=>{
          let value=ts.isArrayLiteralExpression(row)?row.elements[0]:row;
          if(!ts.isStringLiteralLike(value)||ts.isArrayLiteralExpression(row)&&(row.elements.length!==2||!ts.isStringLiteralLike(row.elements[1])))throw Error('nonliteral original variant');
          return {leaf:title.replace('%s',value.text),parameter_id:value.text,parameter_origin:{binding,line:line(row),index}}
        })
      }
      for(const {leaf,...parameter} of variants)rows.push({file,title:prefix+' '+leaf,line:l,expect_sites:count(args[1],'expect'),helper_invocations:count(args[1],'assertParity'),condition:'kernelBuilt',...parameter});
    }
  }
  ts.forEachChild(n,visit)
}
visit(sf);
if(found.size!==want.size||guards!==1||helperCount!==1||helper!==5||new Set(rows.map(r=>r.title)).size!==rows.length)throw Error('unexpected original native gate');
process.stdout.write(JSON.stringify({helper_expect_sites:helper,rows}));
