'use strict';
// Genuine original production local CodeGraph/SqliteStore/GraphTraverser, no provider substitution.
const fs=require('node:fs'),path=require('node:path'),crypto=require('node:crypto'),assert=require('node:assert/strict');
const [up,fixturePath,root,out]=process.argv.slice(2);
const {CodeGraph}=require(path.join(up,'dist/index.js'));
const {SqliteStore}=require(path.join(up,'dist/db/sqlite-store.js'));
const {GraphTraverser}=require(path.join(up,'dist/graph/traversal.js'));
const config=require(path.join(up,'dist/project-config.js'));
const selector=JSON.parse(fs.readFileSync(fixturePath,'utf8')),fixture=selector.fixtures;
const sha=b=>crypto.createHash('sha256').update(b).digest('hex');
function setup(dir,keys){fs.mkdirSync(dir,{mode:0o700});fs.mkdirSync(path.join(dir,'src'),{mode:0o700});for(const k of keys){const a=fixture[k];assert.equal(sha(Buffer.from(a.text)),a.sha256);fs.writeFileSync(path.join(dir,k),a.text,{flag:'wx'});}}
const names=['WorkerService','BaseService','helper','run','main'],kinds=['class','interface','function','method'],paths=Object.keys(fixture),edgeKinds=['calls','references','imports','instantiates'];
function serial(v){return JSON.parse(JSON.stringify(v,(_k,x)=>x instanceof Map?{mapEntries:[...x.entries()]}:x instanceof Set?{setValues:[...x.values()]}:x));}
function actualConfig(dir){return {sourceConfigExists:fs.existsSync(path.join(dir,'spannercg.json')),include:config.loadIncludePatterns(dir),exclude:config.loadExcludePatterns(dir),includeIgnored:config.loadIncludeIgnoredPatterns(dir),extensions:config.loadExtensionOverrides(dir)};}
async function open(dir){const configBefore=actualConfig(dir);const cg=await CodeGraph.init(dir,{config:{include:['src/**/*.ts'],exclude:[]}});const report=await cg.indexAll();return {cg,report,configBefore,configAfter:actualConfig(dir)};}
function store(cg){assert(cg.queries&&cg.db);return new SqliteStore(cg.queries);}
async function census(cg){
 const sqlite=store(cg),raw=cg.db.getDb();
 // Independent exact local relational diagnosis, not a second API implementation.
 const rawNodes=raw.prepare('SELECT * FROM nodes ORDER BY id').all(),rawEdges=raw.prepare('SELECT * FROM edges ORDER BY id').all(),rawFiles=raw.prepare('SELECT * FROM files ORDER BY path').all(),rawRefs=raw.prepare('SELECT * FROM unresolved_refs ORDER BY id').all();
 const nodeKinds=raw.prepare('SELECT kind,count(*) AS count FROM nodes GROUP BY kind ORDER BY kind').all(),edgeKinds=raw.prepare('SELECT kind,count(*) AS count FROM edges GROUP BY kind ORDER BY kind').all();
 const nodes=[...(await sqlite.getNodesByIds(rawNodes.map(r=>r.id))).values()];
 const edges=rawEdges.map(r=>({source:r.source,target:r.target,kind:r.kind,line:r.line??null,column:r.col??null,provenance:r.provenance??null,metadata:r.metadata?JSON.parse(r.metadata):null}));
 return serial({nodes,edges,files:await sqlite.getAllFiles(),filePaths:await sqlite.getAllFilePaths(),counts:await sqlite.getNodeAndEdgeCount(),stats:await sqlite.getStats(),unresolvedReferenceCount:await sqlite.getUnresolvedReferencesCount(),rawLocalSqliteDiagnostic:{nodes:rawNodes,edges:rawEdges,files:rawFiles,unresolvedReferences:rawRefs,nodeKinds,edgeKinds,counts:{nodes:rawNodes.length,edges:rawEdges.length,files:rawFiles.length,unresolvedReferences:rawRefs.length}}});
}
async function capture(cg){
 const s=store(cg),t=new GraphTraverser(s),lines={};let observations=0;
 const record=async(line,label,fn)=>{const a=await fn();observations++;(lines[line]??=[]).push({operation:label,actual:serial(a)});return a;};
 await record(186,'getNodeAndEdgeCount',()=>s.getNodeAndEdgeCount());await record(192,'getStats',()=>s.getStats());
 const worker=await s.getNodesByName('WorkerService');assert(worker.length>0);await record(202,'getNodeById:'+worker[0].id,()=>s.getNodeById(worker[0].id));
 const classes=await s.getNodesByKind('class');await record(202,'getNodesByIds:all actual class IDs',()=>s.getNodesByIds(classes.map(n=>n.id)));
 for(const name of names)await record(215,'getNodesByName:'+name,()=>s.getNodesByName(name));
 for(const k of kinds)await record(215,'getNodesByKind:'+k,()=>s.getNodesByKind(k));
 await record(215,'getNodesByFile:src/worker.ts',()=>s.getNodesByFile('src/worker.ts'));
 await record(215,'getNodesByLowerName:workerservice',()=>s.getNodesByLowerName('workerservice'));
 await record(215,'getNodesByNamePrefix:Worker default',()=>s.getNodesByNamePrefix('Worker'));
 const methods=await s.getNodesByKind('method');assert(methods.length>0);
 for(const n of methods){await record(235,'getOutgoingEdges:'+n.id,()=>s.getOutgoingEdges(n.id));await record(235,'getIncomingEdges:'+n.id,()=>s.getIncomingEdges(n.id));}
 const ids=[...(await s.getNodesByIds(classes.map(n=>n.id))).keys()];
 for(const dir of ['outgoing','incoming','both'])await record(251,'getEdgesForNodes:'+dir,()=>s.getEdgesForNodes(ids,dir));
 await record(251,'getEdgesForNodes:both explicit kinds',()=>s.getEdgesForNodes(ids,'both',edgeKinds));
 await record(264,'findEdgesBetweenNodes:methods+classes',()=>s.findEdgesBetweenNodes([...methods,...classes].map(n=>n.id)));
 await record(272,'getAllFiles',()=>s.getAllFiles());await record(272,'getAllFilePaths',()=>s.getAllFilePaths());await record(272,'getFileByPath:src/worker.ts',()=>s.getFileByPath('src/worker.ts'));
 for(const f of paths){await record(272,'getDependentFilePaths:'+f,()=>s.getDependentFilePaths(f));await record(272,'getDependencyFilePaths:'+f,()=>s.getDependencyFilePaths(f));}
 await record(272,'getNodeNamesByFiles:worker/base',()=>s.getNodeNamesByFiles(['src/worker.ts','src/base.ts']));
 await record(307,'findNodesByExactName:WorkerService,helper default',()=>s.findNodesByExactName(['WorkerService','helper']));
 await record(307,'findNodesByNameSubstring:Service limit20',()=>s.findNodesByNameSubstring('Service',{limit:20}));
 const roots=[(await s.getNodesByName('run')).find(n=>n.kind==='method'),(await s.getNodesByName('helper')).find(n=>n.kind==='function'),(await s.getNodesByName('BaseService'))[0]];assert(roots.every(Boolean));
 for(const n of roots){await record(314,'getCallers:2:'+n.id,()=>t.getCallers(n.id,2));await record(314,'getCallees:2:'+n.id,()=>t.getCallees(n.id,2));await record(314,'getImpactRadius:3:'+n.id,()=>t.getImpactRadius(n.id,3));await record(314,'traverseBFS:both:3:'+n.id,()=>t.traverseBFS(n.id,{direction:'both',maxDepth:3}));}
 for(const q of ['WorkerService','workerservice','helper','Work'])await record(369,'searchNodes:20:'+q,()=>s.searchNodes(q,{limit:20}));
 for(const q of ['orker','helprr'])await record(389,'searchNodes:20:'+q,()=>s.searchNodes(q,{limit:20}));
 for(const q of ['kind:class','run path:worker'])await record(403,'searchNodes:50:'+q,()=>s.searchNodes(q,{limit:50}));
 const authored={caseExact:serial(await s.findNodesByExactName(['workerservice'])),caseSubstring:serial(await s.findNodesByNameSubstring('service',{limit:20})),wildcardPercent:serial(await s.findNodesByNameSubstring('%',{limit:20})),wildcardUnderscore:serial(await s.findNodesByNameSubstring('_',{limit:20})),prefixLimit1:serial(await s.getNodesByNamePrefix('Worker',1)),prefixAstral:serial(await s.getNodesByNamePrefix('𐀀')),astralScope:'Actual U+10000 query; no actual astral identifier source fixture in this baseline.'};
 return {lines,selectedActualTraversalRoots:serial(roots),actualOperations:observations,authoredSearchDifferentContracts:authored};
}
(async()=>{
 setup(root,paths);const a=await open(root);const result={upstream:selector.upstream,source_sha256:selector.source_sha256,actualInitOption:{config:{include:['src/**/*.ts'],exclude:[]}},ignoredByPinnedInitOptions:true,admission:{before:a.configBefore,after:a.configAfter,index:serial(a.report)}};
 try{
  result.initial=await census(a.cg);result.operations=await capture(a.cg);
  const oldIds=new Set(result.initial.nodes.filter(n=>n.filePath==='src/worker.ts').map(n=>n.id));const incoming=result.initial.edges.filter(e=>oldIds.has(e.target)&&!oldIds.has(e.source));
  const nonWorker=paths.filter(f=>f!=='src/worker.ts');
  const admitted={actualInitialFilePaths:result.initial.filePaths,rawInitialFilePaths:result.initial.rawLocalSqliteDiagnostic.files.map(f=>f.path),expected:paths};
  admitted.exactLiteralPathsOnly=JSON.stringify([...admitted.actualInitialFilePaths].sort())===JSON.stringify([...paths].sort())&&JSON.stringify([...admitted.rawInitialFilePaths].sort())===JSON.stringify([...paths].sort());result.admission.literalScope=admitted;
  fs.unlinkSync(path.join(root,'src/worker.ts'));
  const removal=serial(await a.cg.sync());const deleted=await census(a.cg);
  const freshDeleted=root+'-fresh-deleted';setup(freshDeleted,nonWorker);const b=await open(freshDeleted);let deletedFresh;try{deletedFresh=await census(b.cg);}finally{b.cg.destroy();}
  fs.writeFileSync(path.join(root,'src/worker.ts'),fixture['src/worker.ts'].text,{flag:'wx'});
  const restore=serial(await a.cg.sync());const restored=await census(a.cg);
  const freshRestored=root+'-fresh-restored';setup(freshRestored,paths);const c=await open(freshRestored);let restoredFresh;try{restoredFresh=await census(c.cg);}finally{c.cg.destroy();}
  const noop=serial(await a.cg.sync());
  result.lifecycle466={actualInitialIncomingOutside:incoming,nonvacuousInitialIncoming:incoming.length>0,initialMainIncoming:incoming.filter(e=>result.initial.nodes.some(n=>n.id===e.source&&n.filePath==='src/main.ts')),actualRemoval:removal,deleted,deletedFresh,actualSurvivingMainBase:deleted.nodes.filter(n=>nonWorker.includes(n.filePath)&&n.kind!=='file'),actualSurvivingCountsByFile:Object.fromEntries(nonWorker.map(f=>[f,deleted.nodes.filter(n=>n.filePath===f&&n.kind!=='file').length])),actualRestore:restore,restored,restoredFresh,actualNoop:noop,scope:'Real source delete/sync/fresh and restore/sync/fresh. Not original provider bundle/insertEdges operation.'};
 }finally{a.cg.destroy();}
 result.originalProviderBodiesExecuted=0;result.actualLocalObservationsOnly=true;
 fs.writeFileSync(out,JSON.stringify(serial(result),null,2)+'\n',{flag:'wx'});
})().catch(e=>{console.error(e);process.exitCode=1;});
