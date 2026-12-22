export * from './c-rules.mjs';
import {execFileSync} from 'node:child_process';
import {CodeGraph as Graph} from './graph-query.mjs';
function op(v) {
 try{return JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,[],{input:JSON.stringify(v),encoding:'utf8',stdio:['pipe','pipe','pipe'],timeout:10000}));}
 catch(e){if(/unknown rule|unsupported transport/.test(String(e.stderr)))throw Error('Missing frozen SDK operation: '+(v.key||v.op));throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: '+String(e.stderr));}
}
export const blankMetalAttributes=source=>op({op:'normalize',key:'MetalAttributes',source});
export const blankCudaConstructs=source=>op({op:'normalize',key:'CudaConstructs',source});
export const getSupportedLanguages=()=>op({op:'language-modes',source:''});
export const isLanguageSupported=lang=>getSupportedLanguages().includes(lang);
export class CodeGraph extends Graph{
 static initSync(project){return new CodeGraph(project);}
 getNodesByKind(kind){return super.getNodesByKind(kind).map(({metadata,...fields})=>({...metadata,...fields}));}
 getImpactRadius(id,depth){
   const w=this.walk('impact',id,['--depth',String(depth)]);
   // CLI identifies the traversal; exact persisted evidence for each returned edge
   // comes from the source snapshot, not an expectation or a guessed tag.
   const q=this.db.db.prepare("SELECT e.value AS data FROM file f,json_each(f.data,'$.edges') e WHERE f.repo='suite' AND json_extract(e.value,'$.source')=? AND json_extract(e.value,'$.target')=? AND json_extract(e.value,'$.kind')=? AND json_extract(e.value,'$.line') IS ? AND json_extract(e.value,'$.column') IS ?");
   const edges=w.edges.flatMap(e=>{ const rows=q.all(e.from.id,e.to.id,e.kind,e.line??null,e.column??null).map(r=>JSON.parse(r.data)).filter(x=>x.provenance===e.provenance); if(!rows.length)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: traversal edge absent from source snapshot');return rows;});
   return {nodes:new Map([w.root,...w.nodes].map(n=>[n.id,n])),edges};
 }
}
