// Port API transport; all nodes, edges, metadata and residual references come
// from the actual Rust graph. No language-specific policy in this adapter.
import fs from 'node:fs'; import path from 'node:path'; import {createRequire} from 'node:module';
import {CodeGraph as Base} from './cli-core.mjs';
const {DatabaseSync}=createRequire(import.meta.url)('node:sqlite');
export const initGrammars=async()=>{}; export const loadAllGrammars=async()=>{}; // grammars statically linked
export class CodeGraph extends Base {
  static initSync(project,opts={}) {
    if(opts.config)fs.writeFileSync(path.join(project,'spannercg.json'),JSON.stringify(opts.config),{flag:'wx'});
    return new CodeGraph(project);
  }
  get db(){
    if(!this.connection){
      this.connection=new DatabaseSync(this.archive,{readOnly:true});
      this.connection.exec(`CREATE TEMP VIEW unresolved_refs AS SELECT json_extract(r.value,'$.referenceKind') AS reference_kind,r.value AS data FROM main.file f,json_each(f.data,'$.references') r WHERE f.repo='suite';
        CREATE TEMP VIEW published_edges AS SELECT r.value data,json_extract(r.value,'$.source') AS source,json_extract(r.value,'$.target') AS target FROM main.file f,json_each(f.data,'$.edges') r WHERE f.repo='suite';`);
    }
    return this.connection;
  }
  getNodesByName(n){return this.db.prepare("SELECT data FROM main.node WHERE repo='suite' AND name=? ORDER BY path,start_line,id").all(n).map(r=>JSON.parse(r.data));}
  getNode(id){const r=this.db.prepare("SELECT data FROM main.node WHERE repo='suite' AND id=?").get(id);return r?JSON.parse(r.data):null;}
  searchNodes(q){const r=this.cli('query',q,'--limit','100','--json');if(r.truncated||!Array.isArray(r.nodes))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: incomplete search');return r.nodes.map(node=>({node}));}
  getIncomingEdges(id){return this.db.prepare('SELECT data FROM published_edges WHERE target=? ORDER BY data').all(id).map(r=>JSON.parse(r.data));}
  getStats(){const counts=this.db.prepare("SELECT (SELECT count(*) FROM main.edge WHERE repo='suite') AS totalEdges,(SELECT count(*) FROM main.node WHERE repo='suite') AS totalNodes").get();return counts;}
  getCallers(id){const r=this.cli('callers',id,'--limit','100','--json');if(r.root?.id!==id||r.truncated||!Array.isArray(r.nodes))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: incomplete callers');return r.nodes.map(node=>({node}));}
  getImpactRadius(id){const r=this.cli('impact',id,'--depth','4','--json');if(r.root?.id!==id||r.truncated||!Array.isArray(r.nodes))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: incomplete impact');return {nodes:new Map([r.root,...r.nodes].map(n=>[n.id,n]))};}
  // The upstream SQL fallback catches missing internals; ensure the scoped
  // *real* residual view exists and is queryable before entering that body.
  indexAll(){let v;try{v=this.cli('index',this.project);}catch(error){if(String(error.stderr??'').includes('snapshot unchanged on error'))throw Error('NativeExtractionRefused: snapshot unchanged on error');throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: native index failed');}this.db.prepare("SELECT count(*) FROM unresolved_refs WHERE reference_kind='function_ref'").get();return v;}
}

export default CodeGraph;
