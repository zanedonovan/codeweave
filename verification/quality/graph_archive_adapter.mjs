import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import {CodeGraph as Base} from './resolution-base.mjs';
export * from './resolution-base.mjs';
const unsupported=()=>{throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION');};
export {unsupported as Node,unsupported as UnresolvedReference,unsupported as UnresolvedRef,unsupported as extractFromSource,unsupported as scanDirectory,unsupported as buildDefaultIgnore,unsupported as discoverEmbeddedRepoRoots,unsupported as buildScopeIgnore,unsupported as detectLanguage,unsupported as isLanguageSupported,unsupported as getSupportedLanguages,unsupported as isSourceFile,unsupported as normalizePath,unsupported as stripCppTemplateArgs,unsupported as blankCppExportMacros,unsupported as blankCppInlineMacros,unsupported as blankMetalAttributes,unsupported as blankCudaConstructs,unsupported as blankCppAnnotationMacroCalls,unsupported as blankCppApiPrefixMacros,unsupported as blankCppInlineAnnotationMacros,unsupported as blankCLeadingAttrMacros,unsupported as recoverMangledCppName};
const fail=(m)=>{throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: '+m);};
const need=(x,m)=>{if(!x)fail(m);};
const projects=new Map();
function canonicalProject(p) {
    const root=fs.realpathSync(process.env.TMPDIR);
    const exact=path.resolve(p),real=fs.realpathSync(exact);
    need(exact===real && real!==root && real.startsWith(root+path.sep) && fs.statSync(real).isDirectory(),'foreign project');
    return real;
}
const nodeFields=({metadata,...fields})=>({...metadata,...Object.fromEntries(Object.entries(fields).filter(([,v])=>v!==null))});
const same=(a,b)=>a===b || a==null&&b==null;
function idFields(a,b) {return ['id','name','qualifiedName','kind','filePath','language','startLine','endLine'].every(k=>same(a[k],b[k]));}
export class CodeGraph extends Base {
    constructor(project,options={}) {
        const p=canonicalProject(project);
        need(!projects.has(p),'duplicate active project');
        super(p);
        if(options.config!==undefined) {
            const c=options.config;
            need(c&&Object.keys(c).sort().join(',')==='exclude,include'&&Array.isArray(c.include)&&c.include.every(x=>typeof x==='string')&&Array.isArray(c.exclude)&&c.exclude.every(x=>typeof x==='string'),'unsupported project config');
            fs.writeFileSync(path.join(p,'spannercg.json'),JSON.stringify(c),{flag:'wx',mode:0o600});
        }
        need(Object.keys(options).every(k=>k==='config'||k==='index') && (options.index===undefined||typeof options.index==='boolean'),'unsupported init options');
        projects.set(p,this);
    }
    static initSync(project,options={}) {const cg=new CodeGraph(project,options);if(options.index)cg.indexAll();return cg;}
    static async init(project,options={}) {return this.initSync(project,options);}
    indexAll() {const result=super.indexAll();this._indexed=true;return result;}
    resolveReferences() {need(this._indexed,'resolution without index');super.indexAll();return Object.freeze({get stats(){throw Error('UNQUALIFIED_SECOND_RESOLUTION_STATS');}});}
    close() {if(projects.get(this.project)===this)projects.delete(this.project);super.close();}
    destroy() {this.close();}
    getNode(id) {
        const rows=this.sql("SELECT data FROM node WHERE repo='r' AND id=?",id);
        need(rows.length<=1,'repeated node id');
        return rows.length?nodeFields(JSON.parse(rows[0].data)):undefined;
    }
    getNodesByName(name) {return this.sql("SELECT data FROM node WHERE repo='r' AND name=?",name).map(r=>nodeFields(JSON.parse(r.data)));}
    getNodesByKind(kind) {return this.sql("SELECT data FROM node WHERE repo='r' AND kind=?",kind).map(r=>nodeFields(JSON.parse(r.data)));}
    edges(where,args) {
        need(['e.src=?','e.dst=?','e.src=? AND e.dst=?'].includes(where),'unexpected edge predicate');
        const rows=this.sql("SELECT e.src,e.dst,e.kind,e.line,e.col,e.provenance FROM edge e WHERE e.repo='r' AND "+where,...args);
        return rows.map(e=>{
            const raw=this.sql("SELECT j.value AS data FROM file f, json_each(f.data,'$.edges') j WHERE f.repo='r' AND json_extract(j.value,'$.source')=? AND json_extract(j.value,'$.target')=? AND json_extract(j.value,'$.kind')=? AND json_extract(j.value,'$.line') IS ? AND json_extract(j.value,'$.column') IS ? AND json_extract(j.value,'$.provenance')=?",e.src,e.dst,e.kind,e.line,e.col,e.provenance);
            need(raw.length===1,'nonunique/missing raw edge corroboration');
            const v=JSON.parse(raw[0].data);
            need(v.source===e.src&&v.target===e.dst&&v.kind===e.kind&&same(v.line,e.line)&&same(v.column,e.col)&&v.provenance===e.provenance,'raw/normalized edge mismatch');
            return v;
        });
    }
    getIncomingEdges(id){return this.edges('e.dst=?',[id]);}
    getOutgoingEdges(id){return this.edges('e.src=?',[id]);}
    walkEdge(e) {
        need(e.from?.repo==='r'&&e.to?.repo==='r','foreign public edge');
        const candidates=this.edges('e.src=? AND e.dst=?',[e.from.id,e.to.id]).filter(v=>v.kind===e.kind&&same(v.line,e.line)&&same(v.column,e.column)&&v.provenance===e.provenance);
        need(candidates.length===1,'public walk edge lacks exact unique stored observation');
        return candidates[0];
    }
    walk(r,id) {
        need(r.truncated===false&&r.root?.id===id&&r.root.repo==='r'&&Array.isArray(r.nodes)&&Array.isArray(r.edges),'incomplete/foreign public walk');
        const root=this.getNode(id);need(root&&idFields(root,r.root),'public walk root not corroborated');
        const nodes=new Map();
        for(const p of r.nodes){
            const n=this.getNode(p.id);
            need(p.repo==='r'&&n&&idFields(n,p)&&!nodes.has(p.id),'public node not corroborated');
            nodes.set(p.id,n);
        }
        const edges=r.edges.map(e=>this.walkEdge(e));
        need(edges.every(e=>(e.source===id||nodes.has(e.source))&&(e.target===id||nodes.has(e.target))),'public edge endpoint absent');
        return {nodes,edges};
    }
    getCallers(id) {
        const w=this.walk(this.cli('callers',id,'--limit','100','--json'),id);
        return w.edges.map(edge=>{const node=w.nodes.get(edge.source);need(node&&edge.target===id,'unexpected caller direction');return {node,edge};});
    }
    getImpactRadius(id,depth=3) {need(Number.isInteger(depth)&&depth>=1&&depth<=10,'unsupported impact depth');const w=this.walk(this.cli('impact',id,'--depth',String(depth),'--json'),id);need(!w.nodes.has(id),'repeated public impact root');w.nodes.set(id,this.getNode(id));return {...w,roots:[id]};}
    searchNodes(query,options={}) {
        need(Object.keys(options).every(k=>k==='limit')&&Number.isInteger(options.limit??20)&&(options.limit??20)>=1&&(options.limit??20)<=100,'unsupported search options');
        const r=this.cli('query',query,'--limit',String(options.limit??20),'--json');
        need(r.truncated===false&&Array.isArray(r.nodes),'incomplete public query');
        return r.nodes.map(p=>{const node=this.getNode(p.id);need(p.repo==='r'&&node&&idFields(node,p),'search node not corroborated');return {node};});
    }
    getStats() {
        const r=this.cli('status','--json');
        need(Number.isSafeInteger(r.counts?.files)&&r.counts.files>=0&&Number.isSafeInteger(r.counts?.nodes)&&r.counts.nodes>=0,'missing public stored counts');
        return {fileCount:r.counts.files,nodeCount:r.counts.nodes};
    }
    getDetectedFrameworks() {
        const r=this.cli('status','--json');need(Array.isArray(r.frameworkEvidence)&&r.frameworkEvidence.every(e=>typeof e.name==='string'),'missing public framework evidence');
        return [...new Set(r.frameworkEvidence.map(e=>e.name))];
    }
    getFileDependents(file) {
        const r=this.cli('node','--file',file,'--symbols-only','--json');
        need(r.file===file&&r.dependentFilesTruncated===false&&Array.isArray(r.localDependentFiles)&&r.localDependentFiles.every(x=>typeof x==='string'),'incomplete public file-dependents result');
        return r.localDependentFiles;
    }
}
export default CodeGraph;
export async function initGrammars(){
    const p=fs.mkdtempSync(path.join(os.tmpdir(),'graph-bootstrap-'));let cg;
    try {fs.writeFileSync(path.join(p,'probe.ts'),'export const ready = 1;');cg=CodeGraph.initSync(p,{index:true});need(cg.getNodesByName('ready').some(n=>n.name==='ready'&&n.filePath==='probe.ts'&&n.kind!=='file'),'native bootstrap parser unavailable');}
    finally {cg?.close();fs.rmSync(p,{recursive:true,force:true});}
}
export const loadAllGrammars=initGrammars;
const sqlFixturePaths=new Set(['src/page.php','index.php','app/page.php']);
export const DatabaseConnection={open(file){
    const p=canonicalProject(path.dirname(path.dirname(file)));
    need(file===path.join(p,'.spannercg','spannercg.db')&&projects.has(p),'unregistered SQL fixture root');
    const cg=projects.get(p);
    return {getDb(){return {prepare(sql){
        const m=/^select dst\.kind as dstKind, dst\.file_path as dstPath from edges e join nodes src on e\.source = src\.id join nodes dst on e\.target = dst\.id where e\.kind = 'imports' and src\.kind = 'file' and src\.file_path = '([^']+)'$/.exec(sql.trim().replace(/\s+/g,' '));
        need(m&&sqlFixturePaths.has(m[1]),'unsupported SQL fixture query');
        return {all(...args){
            need(args.length===0,'unexpected SQL arguments');
            const rows=cg.sql("SELECT e.src,e.dst,d.kind AS dstKind,d.path AS dstPath FROM edge e JOIN node s ON s.repo=e.repo AND s.id=e.src JOIN node d ON d.repo=e.repo AND d.id=e.dst WHERE e.repo='r' AND e.kind='imports' AND s.kind='file' AND s.path=?",m[1]);
            return rows.map(r=>{
                const es=cg.edges('e.src=? AND e.dst=?',[r.src,r.dst]).filter(e=>e.kind==='imports');
                need(es.length===1,'SQL fixture edge not raw-correlated');
                return {dstKind:r.dstKind,dstPath:r.dstPath};
            });
        }};
    }}}};
}};
