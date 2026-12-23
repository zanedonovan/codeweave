// Shape adapters only. Ranking, traversal, formatting and bounded source live in Rust.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {execFileSync} from 'node:child_process';
export default class Graph {
  static initSync(root){return new Graph(root)}
  constructor(root){this.root=root;this.temp=fs.mkdtempSync(path.join(os.tmpdir(),'context-result-'));this.db=path.join(this.temp,'snapshot.db')}
  raw(...args){return execFileSync(process.env.CODEWEAVE_BODY_BINARY,['--db',this.db,'--repo','context','--json',...args],{encoding:'utf8',timeout:45000})}
  indexAll(){return this.raw('index',this.root,...(process.env.CONTEXT_RETAIN==='1'?['--store-source']:[]))}
  destroy(){fs.rmSync(this.temp,{recursive:true,force:true})}
  getNodesByKind(kind){const r=JSON.parse(this.raw('query','kind:'+kind,'--limit','100'));if(r.truncated)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: truncated kind inventory');return r.nodes}
  getCode(id){const r=JSON.parse(this.raw('node',id,'--include-code'));const n=r.nodes.find(n=>n.id===id);return n?.code?.text??null}
  args(input,opts){const opt=[];if(typeof input==='object'&&input.description)opt.push('--description',input.description);
    for(const [k,f] of [['traversalDepth','--depth'],['maxNodes','--max-nodes'],['maxCodeBlocks','--max-code-blocks'],['maxCodeBlockSize','--max-code-block-size']])if(opts[k]!==undefined)opt.push(f,String(opts[k]));
    if(opts.includeCode===false)opt.push('--no-code');return ['context',typeof input==='string'?input:input.title,...opt]}
  findRelevantContext(q,o={}){const r=JSON.parse(this.raw(...this.args(q,{...o,includeCode:false})));return {...r,nodes:new Map(r.nodes.map(n=>[n.id,n])),roots:r.entryPoints.map(k=>k.id)}}
  buildContext(q,o={}){return this.raw(...this.args(q,o),...(o.format==='markdown'?['--markdown']:[]))}
}
