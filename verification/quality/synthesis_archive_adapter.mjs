// Scoped original project graph replay. No upstream source fallback or generated metadata.
import fs from 'node:fs';
import {CodeGraph as Graph} from './graph-base.mjs';
export {initGrammars,loadAllGrammars,Node,ResolutionContext,matchMethodCall,UnresolvedRef} from './graph-base.mjs';
const fail=m=>{throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: '+m);};
const need=(v,m)=>{if(!v)fail(m);};
const same=(a,b)=>a===b||a==null&&b==null;
const contract=JSON.parse(fs.readFileSync(new URL('./synthesis-contract.json',import.meta.url),'utf8'));
// These imports exist only in unselected test bodies. Never load the original module.
const deny=()=>fail('unselected resolver/extractor API');
export {deny as reactNativeBridgeResolver,deny as expoModulesResolver,deny as fabricViewResolver,deny as drupalResolver,deny as extractFromSource,deny as Language};
const rawJoin=`f.repo=e.repo AND json_extract(j.value,'$.source')=e.src AND json_extract(j.value,'$.target')=e.dst AND json_extract(j.value,'$.kind')=e.kind AND json_extract(j.value,'$.line') IS e.line AND json_extract(j.value,'$.column') IS e.col AND json_extract(j.value,'$.provenance')=e.provenance`;
const views=`WITH nodes AS (SELECT id,name,kind,path AS file_path,qname AS qualified_name,language,json_extract(data,'$.signature') AS signature,json_extract(data,'$.docstring') AS docstring,json_extract(data,'$.metadata.decorators') AS decorators FROM main.node WHERE repo='r'), edges AS (SELECT e.src AS source,e.dst AS target,e.kind,json_extract(j.value,'$.metadata') AS metadata FROM main.edge e JOIN main.file f ON f.repo=e.repo JOIN json_each(f.data,'$.edges') j ON ${rawJoin} WHERE e.repo='r') `;
export function originalQuery(graph,source,args=[],mode='all') {
    need(typeof source==='string'&&Array.isArray(args),'unsupported original SQL observation');
    const sql=source.trim().replace(/\s+/g,' ');
    const rule=Object.hasOwn(contract.sql,sql)?contract.sql[sql]:null;
    need(rule&&rule.modes.includes(mode)&&(rule.params.length===0?args.length===0:args.length===1&&typeof args[0]==='string'&&rule.params.includes(args[0])),'unsupported original SQL observation');
    const total=graph.sql("SELECT count(*) AS n FROM main.edge WHERE repo='r'")[0]?.n;
    need(Number.isSafeInteger(total)&&total>=0&&total<=10000,'SQL observation edge budget exceeded');
    const bad=graph.sql(`SELECT e.rowid FROM main.edge e LEFT JOIN main.file f ON f.repo=e.repo LEFT JOIN json_each(f.data,'$.edges') j ON ${rawJoin} WHERE e.repo='r' GROUP BY e.rowid HAVING COUNT(j.value)<>1 LIMIT 1`);
    need(!bad.length,'nonunique/missing raw edge corroboration');
    const duplicate=graph.sql("SELECT 1 FROM main.edge WHERE repo='r' GROUP BY src,dst,kind,line,col,provenance HAVING COUNT(*)<>1 LIMIT 1");
    need(!duplicate.length,'duplicate normalized edge');
    const missing=graph.sql("SELECT 1 FROM main.edge e LEFT JOIN main.node s ON s.repo=e.repo AND s.id=e.src LEFT JOIN main.node t ON t.repo=e.repo AND t.id=e.dst WHERE e.repo='r' AND (s.id IS NULL OR t.id IS NULL) LIMIT 1");
    need(!missing.length,'foreign or missing edge endpoint');
    const nodes=graph.sql("SELECT count(*) AS n FROM main.node WHERE repo='r'")[0]?.n;
    need(Number.isSafeInteger(nodes)&&nodes>=0&&nodes<=10000,'SQL observation node budget exceeded');
    // Validate normalized node observations against actual node data, not a JS reclassification.
    const mismatches=graph.sql("SELECT 1 FROM main.node WHERE repo='r' AND (json_extract(data,'$.id') IS NOT id OR json_extract(data,'$.name') IS NOT name OR json_extract(data,'$.kind') IS NOT kind OR json_extract(data,'$.filePath') IS NOT path OR json_extract(data,'$.qualifiedName') IS NOT qname OR json_extract(data,'$.language') IS NOT language) LIMIT 1");
    need(!mismatches.length,'raw/normalized node mismatch');
    const rows=graph.sql(views+sql,...args);
    need(Array.isArray(rows)&&rows.length<=10000,'SQL observation result budget exceeded');
    if(mode==='get'){need(rows.length<=1,'nonunique original SQL get observation');return rows[0];}
    return rows;
}
export class CodeGraph {
    constructor(project,options={}) {
        need(Object.keys(options).every(k=>k==='silent')&&(options.silent===undefined||typeof options.silent==='boolean'),'unsupported original graph options');
        this.graph=new Graph(project);
    }
    static initSync(project,options){return new CodeGraph(project,options);}
    static async init(project,options){return this.initSync(project,options);}
    indexAll(){return this.graph.indexAll();}
    close(){this.graph.close();}
    destroy(){this.close();}
    getNode(id){return this.graph.getNode(id);}
    getNodesByKind(kind){return this.graph.getNodesByKind(kind);}
    getNodesByName(name){return this.graph.getNodesByName(name);}
    getIncomingEdges(id){return this.graph.getIncomingEdges(id);}
    getOutgoingEdges(id){return this.graph.getOutgoingEdges(id);}
    getCallers(id){return this.graph.getCallers(id);}
    getCallees(id){
        const w=this.graph.walk(this.graph.cli('callees',id,'--limit','100','--json'),id);
        return w.edges.map(edge=>{const node=w.nodes.get(edge.target);need(node&&edge.source===id,'unexpected callee direction');return {node,edge};});
    }
    getNodesInFile(file){
        need(typeof file==='string'&&file.length<=1024&&file.split('/').every(x=>x&&x!=='.'&&x!=='..')&&!file.includes('\\'),'invalid indexed file request');
        const rows=this.graph.sql("SELECT id,data FROM main.node WHERE repo='r' AND path=?",file);
        return rows.map(({id,data})=>{const n=this.graph.getNode(id),raw=JSON.parse(data);need(n&&raw.id===id&&n.filePath===file&&same(n.qualifiedName,raw.qualifiedName),'indexed file node mismatch');return n;});
    }
    get db(){
        return {db:{prepare:(sql)=>({all:(...args)=>originalQuery(this.graph,sql,args,'all'),get:(...args)=>originalQuery(this.graph,sql,args,'get')})}};
    }
}
export default CodeGraph;
