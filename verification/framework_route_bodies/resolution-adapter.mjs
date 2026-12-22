// Transport over the existing public CLI + read-only persisted facts. In
// particular do NOT synthesize React implementation from an npm dependency key.
import Base from './resolution-base.mjs';
export * from './resolution-base.mjs';
export class CodeGraph extends Base{
 static initSync(project,options={}) {const cg=new CodeGraph(project);if(options.index)cg.indexAll();return cg;}
 static async init(project,options={}) {return this.initSync(project,options);}
 getDetectedFrameworks(){return [...new Set([...(this.cli('status').frameworkEvidence??[]).map(r=>r.name),...this.sql("SELECT DISTINCT json_extract(data,'$.metadata.framework') AS n FROM node WHERE repo='r' AND json_type(data,'$.metadata.framework')='text' ORDER BY n").map(r=>r.n)])];}
 getStats(){const {counts}=this.cli('status');return {fileCount:counts.files,nodeCount:counts.nodes};}
 resolveReferences(){this.indexAll();const {resolutionHealth}=this.cli('status');if(!Number.isSafeInteger(resolutionHealth?.attempted))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: missing indexed pass');return {stats:{total:resolutionHealth.attempted}};}
}
export default CodeGraph;
