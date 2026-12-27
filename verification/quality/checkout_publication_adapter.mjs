// Isolated P238 diagnostic. Exact local production CLI transports only.
import fs from 'node:fs';
import path from 'node:path';
import {spawnSync} from 'node:child_process';
import {PrivateIndex,fixtureRoot,pathValue,requireFact} from './checkout-cli.mjs';
const profile=process.env.P238_PROFILE;
requireFact(['full-index','pipeline','status'].includes(profile),'unknown index cohort');
const unsupported=()=>{throw Error('UNSUPPORTED_CHECKOUT_DIRECTORY_EXPORT');};
// The only admitted non-graph call is the exact extraction suite grammar warmup.
// Native production indexing has its own pinned grammars; no JS source fallback.
export function initGrammars(){requireFact(profile==='full-index','foreign warmup');}
export function loadAllGrammars(){requireFact(profile==='full-index','foreign warmup');}
export const extractFromSource=unsupported,scanDirectory=unsupported,buildDefaultIgnore=unsupported,
 discoverEmbeddedRepoRoots=unsupported,buildScopeIgnore=unsupported,detectLanguage=unsupported,
 isLanguageSupported=unsupported,getSupportedLanguages=unsupported,isSourceFile=unsupported,
 stripCppTemplateArgs=unsupported,blankCppExportMacros=unsupported,blankCppInlineMacros=unsupported,
 blankMetalAttributes=unsupported,blankCudaConstructs=unsupported,blankCppAnnotationMacros=unsupported,
 blankCppAnnotationMacroCalls=unsupported,blankCppApiPrefixMacros=unsupported,blankCppInlineAnnotationMacros=unsupported,
 blankCLeadingAttrMacros=unsupported,recoverMangledCppName=unsupported,normalizePath=unsupported;
function count(v){requireFact(Number.isSafeInteger(v)&&v>=0,'missing indexed counter');return v;}
function revision(v){requireFact(typeof v==='string'&&v.startsWith('cg1-ast:')&&v.length<=256,'invalid indexed revision');return v;}
function selectedScope(value,countExpected){
 requireFact(value&&Object.keys(value).sort().join(',')==='files,kind,scope'
   &&value.kind==='fileLocalSelected'&&value.scope==='selectedPathsOnly'
   &&count(value.files)===countExpected,'invalid selected publication scope');
 return value;
}
function selectedOrigin(value){
 requireFact(value&&Object.keys(value).sort().join(',')==='gitState,immutable,origin'
   &&value.gitState==='selectedPathsOnly'&&value.origin==='scopedWorktree'&&value.immutable===false,
   'invalid selected publication origin');
}
function selectedRevision(s){
 requireFact(profile==='full-index'&&typeof s.revision==='string'&&/^cg1-selected:v1:[0-9a-f]{64}$/.test(s.revision)
   &&s.index?.state==='publishedUnqualified'&&s.index.scan===null,'invalid selected indexed revision/disposition');
 selectedScope(s.index.scope,count(s.counts?.files));selectedOrigin(s.provenance);
 return s.revision;
}
function changes(v){
 const all=[];
 for(const name of ['added','modified','removed']){
  requireFact(Array.isArray(v?.[name])&&v[name].length<=256,'incomplete changes');
  all.push(...v[name].map(pathValue));
 }
 requireFact(new Set(all).size===all.length,'duplicate changed file');
 return v;
}
function native(db,args,{request,raw=false}={}){
 const binary=process.env.CODEWEAVE_BODY_BINARY;
 requireFact(typeof binary==='string'&&path.isAbsolute(binary),'missing held subject');
 const reply=spawnSync(binary,['--db',db,'--repo','r',...args],{encoding:'utf8',
   ...(request===undefined?{}:{input:JSON.stringify(request)+'\n'}),timeout:45000,maxBuffer:8*1024*1024});
 if(reply.error||reply.signal||!Number.isInteger(reply.status))throw Error('BROKEN_CHECKOUT_TRANSPORT: unavailable native child');
 if(reply.status!==0)throw Error('CHECKOUT_CLI_NONZERO: exit '+reply.status+': '+String(reply.stderr).slice(0,2000));
 if(raw)return reply.stdout;
 try{return JSON.parse(reply.stdout)}catch{throw Error('BROKEN_CHECKOUT_TRANSPORT: invalid native JSON')}
}
export class CodeGraph extends PrivateIndex {
 constructor(root,options={}){
  super(root);
  this.selectedPaths=null;
  requireFact(Object.keys(options).every(k=>k==='config'),'unreviewed initialization option');
  if(options.config!==undefined){
   requireFact(profile==='pipeline'&&JSON.stringify(options.config)===JSON.stringify({include:['**/*.ts'],exclude:[]}),
     'unreviewed original pipeline configuration');
   fs.writeFileSync(path.join(this.root,'spannercg.json'),JSON.stringify(options.config),{flag:'wx',mode:0o600});
  }
  // The original status bodies themselves invoke the default local archive CLI.
  // Keep the actual archive in that exact fixture root for those four bodies.
  if(profile==='status'){
   requireFact(!fs.existsSync(path.join(this.root,'.spannercg')),'foreign default archive');
   this.db=path.join(this.root,'.spannercg','index.sqlite3');
  }
  const r=this.cli('setup','--create-repo','r');
  requireFact(r.repo==='r'&&r.repositoryState==='unindexed'&&r.database===this.db,'unqualified actual initial archive');
 }
 static initSync(root,opts={}){return new CodeGraph(root,opts)}
 static async init(root,opts={}){return this.initSync(root,opts)}
 close(){this.destroy()}
 // PrivateIndex owns only this temporary archive. The status profile's actual
 // default archive is removed by the unchanged original fixture afterEach.
 destroy(){super.destroy()}
 status(){
  const s=this.cli('status');
  requireFact(s.repo==='r'&&['unindexed','published'].includes(s.repositoryState),'foreign status');
  if(s.repositoryState==='published'){
   if(this.selectedPaths===null)revision(s.revision);
   else selectedRevision(s);
  }
  return s;
 }
 inspect(operation,extra={}){
  const s=this.status();requireFact(s.repositoryState==='published','local metadata without publication');
  const v=native(this.db,['inspect-index','--revision',this.selectedPaths===null?revision(s.revision):selectedRevision(s)],{request:{operation,...extra}});
  requireFact(v.repo==='r'&&v.revision===s.revision&&v.operation===operation,'foreign held metadata envelope');
  return v;
 }
 publish(r){
  requireFact(r?.repo==='r'&&typeof r.published==='boolean','invalid actual publication receipt');
  const s=this.status();requireFact(s.repositoryState==='published'&&s.revision===(this.selectedPaths===null?revision(r.revision):r.revision),'unbound publication receipt');
  if(this.selectedPaths!==null){
   selectedScope(r.selectedScope,count(s.counts.files));selectedOrigin(r.provenance);
   requireFact(r.files===s.counts.files&&r.publicationScan===undefined,'inconsistent selected publication accounting');
   this.selectedRoster(s);
  }
  const skipped=count(r.skippedUnsupported)+count(r.skippedOversized)+count(r.skippedBinary);
  this.report=r;
  const value={success:r.published,filesIndexed:count(r.files),nodesCreated:count(r.nodes),
    edgesCreated:count(r.structuralEdges)+count(r.heuristicEdges),filesSkipped:skipped};
  // Only a clean native scan proves equivalence to the original's no-error
  // count. Native diagnostic files are indexed files, not original errored
  // files. Never substitute a nonzero diagnostic count for the latter.
  const scan=r.publicationScan;
  if(scan&&JSON.stringify(scan)===JSON.stringify(s.index?.scan)){
   const parseFailures=scan.parseFailures===undefined?0:count(scan.parseFailures);
   requireFact((scan.version===1&&parseFailures===0)||(scan.version===2&&parseFailures>0),'wrong actual scan version');
   requireFact(count(r.parseFailureFiles??0)===parseFailures,'unreconciled actual parse failure count');
   const observed=count(scan.indexed)+count(scan.skippedUnsupported)+count(scan.skippedOversized)+count(scan.skippedBinary)+parseFailures;
   requireFact(observed===count(scan.consideredByPolicy),'unreconciled actual scan');
   if(parseFailures===0&&count(scan.diagnosticFiles)===0&&Array.isArray(r.warnings)&&r.warnings.length===0&&count(r.parseRecoveryFiles)===0){
    value.filesDiscovered=scan.consideredByPolicy; value.filesErrored=scan.diagnosticFiles; value.errors=r.warnings;
   }
  }
  return value;
 }
 indexAll(){return this.publish(this.cli('index',this.root))}
 indexFiles(paths){
  requireFact(profile==='full-index'&&Array.isArray(paths)&&paths.length>0&&paths.length<=3&&new Set(paths).size===paths.length,'unreviewed selected file set');
  // Exact fresh/selective semantics. Never index the full project or seed with
  // an ordinary index as a fallback to an unsupported selective publication.
  this.selectedPaths=paths.map(pathValue).sort();
  return this.publish(this.cli('sync',this.root,...paths.flatMap(p=>['--path',pathValue(p)])));
 }
 selectedRoster(status){
  requireFact(this.selectedPaths!==null&&selectedRevision(status)===status.revision,'missing selected-only fixture authority');
  const roster=this.files();
  requireFact(roster.revision===status.revision&&roster.files.length===status.counts.files
    &&JSON.stringify(roster.files.map(f=>pathValue(f.path)).sort())===JSON.stringify(this.selectedPaths),
    'selected publication does not match exact requested file roster');
  return roster;
 }
 getFiles(){
  const f=this.selectedPaths===null?this.files():this.selectedRoster(this.status());
  requireFact(f.files.every(x=>typeof x.language==='string'&&x.language.length>0),'missing actual file language');return f.files;
 }
 getFile(file){
  file=pathValue(file);
  const r=this.inspect('files',{paths:[file]});
  requireFact(Array.isArray(r.files)&&r.files.length<=1&&r.files.every(f=>f.path===file),'foreign indexed file row');
  if(!r.files.length)return undefined;
  const value=r.files[0];
  requireFact(typeof value.language==='string'&&Number.isSafeInteger(value.nodeCount)&&value.nodeCount>=0
    &&(value.contentHash===null||typeof value.contentHash==='string'&&/^[0-9a-f]{64}$/.test(value.contentHash)),'invalid stored file identity');
  // Only the stored digest may satisfy getFile().contentHash. No checkout hash
  // or fallback value is substituted when native metadata is absent.
  return {...value,contentHash:value.contentHash===null?undefined:value.contentHash};
 }
 getNodesInFile(file){
  file=pathValue(file);const f=this.getFile(file);
  const r=this.inspect('nodes',{selector:{match:'files',paths:[file]}});
  requireFact(Array.isArray(r.nodes)&&r.nodes.every(n=>n.filePath===file&&typeof n.id==='string'&&typeof n.name==='string'&&typeof n.kind==='string')
    &&new Set(r.nodes.map(n=>n.id)).size===r.nodes.length&&r.nodes.length===(f?.nodeCount??0),'incomplete exact indexed nodes');
  return r.nodes;
 }
 getChangedFiles(){const v=this.cli('changes',this.root);return changes(v)}
 sync(){const r=this.cli('sync',this.root);this.publish(r);const d=changes(r.sourceChanges);
  return {filesAdded:d.added.length,filesModified:d.modified.length,filesRemoved:d.removed.length};}
 getStats(){
  const r=this.inspect('stats').stats;
  requireFact(r&&r.edgesByKind&&typeof r.edgesByKind==='object'&&!Array.isArray(r.edgesByKind),'missing actual edge-kind counts');
  const edges=Object.values(r.edgesByKind).reduce((a,v)=>a+count(v),0);
  requireFact(edges===count(r.explicitEdges),'unreconciled actual stored edge-kind counts');
  return {fileCount:count(r.files),nodeCount:count(r.nodes),edgeCount:r.explicitEdges,edgesByKind:r.edgesByKind};
 }
 reinitializeResolver(){
  // Only the current integrated publication receipt may support the original
  // query contract. There is no standalone native resolver pass to synthesize.
  const s=this.status();requireFact(this.report&&this.report.revision===s.revision,'missing matching completed publication');
 }
 resolveReferences(){
  const s=this.status();requireFact(this.report&&this.report.revision===s.revision,'missing matching completed publication');
  const total=count(s.counts?.referenceSites),unresolved=count(this.report.unresolvedReferences);
  requireFact(unresolved<=total,'unreconciled native reference counts');
  return {stats:{total,resolved:total-unresolved}};
 }
 searchNodes(query,opts={}){
  const limit=opts.limit??20;requireFact(typeof query==='string'&&Object.keys(opts).every(k=>k==='limit')&&Number.isInteger(limit)&&limit>0&&limit<=100,'unreviewed ranked query');
  const r=this.cli('query',query,'--limit',String(limit));
  requireFact(r.repo==='r'&&r.revision===this.status().revision&&Array.isArray(r.nodes)&&r.nodes.length<=limit&&r.nodes.every(n=>n.repo==='r'&&typeof n.id==='string'&&typeof n.name==='string')&&new Set(r.nodes.map(n=>n.id)).size===r.nodes.length,'foreign ranked query result');
  return r.nodes.map(node=>({node}));
 }
 getCallers(id){
  requireFact(typeof id==='string'&&id.length>0,'unreviewed caller identity');const r=this.cli('callers',id,'--limit','100');
  requireFact(r.repo==='r'&&r.revision===this.status().revision&&r.truncated===false&&r.root?.id===id&&Array.isArray(r.nodes)&&Array.isArray(r.edges),'incomplete actual caller graph');
  const nodes=new Map(r.nodes.map(n=>[n.id,n]));requireFact(nodes.size===r.nodes.length,'duplicate caller identity');
  return r.edges.filter(e=>e.kind==='calls'&&e.to.id===id).map(e=>{const node=nodes.get(e.from.id);requireFact(node,'foreign caller endpoint');return {node,edge:e}});
 }
 buildContext(query,opts={}){
  requireFact(typeof query==='string'&&opts.format==='markdown'&&Number.isSafeInteger(opts.maxNodes)&&opts.maxNodes>0&&opts.maxNodes<=24,'unreviewed context profile');
  return native(this.db,['context',query,'--markdown','--max-nodes',String(opts.maxNodes)],{raw:true});
 }
 getLastIndexedAt(){
  const raw=this.status().lastIndexed;if(raw===null)return null;
  requireFact(typeof raw==='string'&&Number.isFinite(Date.parse(raw)),'invalid actual indexed timestamp');return Date.parse(raw);
 }
 getIndexState(){return this.status().index?.state;}
}
export default CodeGraph;
