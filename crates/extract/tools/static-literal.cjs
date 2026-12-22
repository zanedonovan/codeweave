// Decode only literal expressions; no fixture code is evaluated.
module.exports = ts => function constant(n,env){
  if(!n)return;
  if(ts.isStringLiteralLike(n))return n.text;
  if(ts.isParenthesizedExpression(n)||ts.isAsExpression(n))return constant(n.expression,env);
  if(ts.isIdentifier(n))return env.get(n.text);
  if(ts.isBinaryExpression(n)&&n.operatorToken.kind===ts.SyntaxKind.PlusToken){
    const l=constant(n.left,env),r=constant(n.right,env); if(typeof l==='string'&&typeof r==='string')return l+r;
  }
  if(ts.isArrayLiteralExpression(n)){const a=n.elements.map(x=>constant(x,env));if(a.every(x=>typeof x==='string'))return a;}
  if(ts.isCallExpression(n)&&ts.isPropertyAccessExpression(n.expression)){
    const base=constant(n.expression.expression,env),method=n.expression.name.text;
    if(base!==undefined&&method==='trim'&&typeof base==='string'&&!n.arguments.length)return base.trim();
    const sep=constant(n.arguments[0],env);if(method==='join'&&Array.isArray(base)&&n.arguments.length===1&&typeof sep==='string')return base.join(sep);
  }
}
