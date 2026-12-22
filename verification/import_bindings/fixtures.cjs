// Parse literal in-test fs.writeFileSync operands; never evaluate analyzed code.
const fs=require('node:fs'),path=require('node:path');
const root=path.resolve(process.argv[2]),ts=require(require.resolve('typescript',{paths:[root]}));
const sf=ts.createSourceFile('extraction.test.ts',fs.readFileSync(0,'utf8'),ts.ScriptTarget.Latest,true);
const want=new Set([8764,8802,8893,8911,9046]),out={};
function visit(n) {
  const line=sf.getLineAndCharacterOfPosition(n.getStart()).line+1;
  if(ts.isCallExpression(n)&&n.expression.getText(sf)==='it'&&want.has(line)){
    const files={};
    function writes(k){
      if(ts.isCallExpression(k)&&k.expression.getText(sf)==='fs.writeFileSync'){
        const [p,s]=k.arguments;
        if(!ts.isCallExpression(p)||p.expression.getText(sf)!=='path.join'||p.arguments[0].getText(sf)!=='dir'||!ts.isStringLiteralLike(s)||k.arguments.length!==2)throw Error('nonliteral original');
        const parts=p.arguments.slice(1).map(x=>{if(!ts.isStringLiteralLike(x)||!/^[-.\w]+$/.test(x.text)||['.','..','.git'].includes(x.text))throw Error('escaping/nonliteral path');return x.text;});
        const key=parts.join('/');if(!key||key in files)throw Error('duplicate/empty path');files[key]=s.text;
      }
      ts.forEachChild(k,writes);
    }
    writes(n.arguments[1]);out[line]=files;return;
  }
  ts.forEachChild(n,visit);
}
visit(sf);if(Object.keys(out).length!==5)throw Error('missing original bodies');console.log(JSON.stringify(out));
