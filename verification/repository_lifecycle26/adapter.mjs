// Fixed local test transport: actual explicit repository init, native read/query and
// guarded clear. Never invent a published/complete state from a JS fixture.
import fs from 'node:fs'; import path from 'node:path'; import {spawnSync} from 'node:child_process';
import {CodeGraph as Base} from './foundation.mjs';
export {getCodeGraphDir,getDatabasePath,isInitialized,validateDirectory,codeGraphDirName,isCodeGraphDataDir,removeDatabaseFiles} from './foundation.mjs';
export {DatabaseConnection} from './archive.mjs';
const binary=process.env.CODEWEAVE_BODY_BINARY, probe=path.join(path.dirname(binary),'storage-probe');
const broken=m=>{throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: '+m)};
function command(exe,args,cwd,input){
 const p=spawnSync(exe,args,{cwd,input,encoding:'utf8',timeout:45000,maxBuffer:16<<20});
 if(p.error||p.signal)broken('subprocess failed '+(p.error?.message||p.signal));
 if(p.status!==0)throw Error(String(p.stderr||p.stdout).trim());
 return p.stdout;
}
export class CodeGraph extends Base {
 static initSync(root,opts={}){
  if(opts.config)fs.writeFileSync(path.join(root,'spannercg.json'),JSON.stringify(opts.config),{flag:'wx'});
  command(binary,['setup','--create-repo','r'],root);
  return new this(root);
 }
 archive(op){
  const rows=command(probe,[op==='stats'?'read':'initialize',this.db],this.root,JSON.stringify([op])+'\nclose\n').trim().split('\n').map(l=>JSON.parse(l));
  if(rows.length!==2||rows[0].error||rows[1].ok!==true)broken('archive operation failed');
  return rows[1].value;
 }
 getStats(){
  const stats=super.getStats(), db=this.archive('stats');
  if(db.nodeCount!==stats.nodeCount||db.edgeCount!==stats.edgeCount||db.fileCount!==stats.fileCount)broken('fixture scope disagrees with archive');
  return {...stats,dbSizeBytes:db.dbSizeBytes};
 }
 optimize(){this.archive('optimize')}
 clear(){
  const revision=this.cli('status').revision;
  if(typeof revision!=='string')broken('missing CAS revision');
  this.cli('clear-repo','r','--yes','--at-revision',revision);
 }
 getLastIndexedAt(){
  const raw=this.cli('status').lastIndexed;
  if(raw===null)return null;
  if(typeof raw!=='string'||!Number.isFinite(Date.parse(raw)))broken('invalid native timestamp');
  return Date.parse(raw);
 }
 getIndexState(){return this.cli('status').index.state}
 indexAll(){
  const v=this.cli('index','.');this.report=v;
  const scan=v.publicationScan,status=this.cli('status');
  if(!scan||v.revision!==status.revision||JSON.stringify(scan)!==JSON.stringify(status.index.scan))broken('unbound full-scan receipt');
  if(scan.diagnosticFiles!==0||v.warnings.length!==0)throw Error('NATIVE_API_DIFFERENCE: no lossless original error object mapping');
  return {filesDiscovered:scan.consideredByPolicy,filesIndexed:scan.indexed,filesSkipped:scan.skippedUnsupported+scan.skippedOversized+scan.skippedBinary,filesErrored:0,errors:[],success:v.published,nodesCreated:v.nodes,edgesCreated:v.structuralEdges+v.heuristicEdges};
 }
}
export default CodeGraph;
