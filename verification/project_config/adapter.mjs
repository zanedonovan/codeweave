// Only bridge the source API to the real config/project archive chosen by this fixture.
import {execFileSync} from 'node:child_process';
import {createRequire} from 'node:module';
const {DatabaseSync}=createRequire(import.meta.url)('node:sqlite');
import path from 'node:path';
function cli(...a) {
    try {return JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,a,{encoding:'utf8',timeout:45000,stdio:['ignore','pipe','pipe']}));}
    catch(e){if(!Number.isInteger(e.status)||e.status===0)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: CLI failed to execute or return JSON');throw Error('native command refused: '+String(e.stderr).trim().split('\n')[0]);}
}
export const clearProjectConfigCache=()=>{}; // actual native process rereads each call
export const loadIncludeIgnoredPatterns=p=>cli('project-config',p).includeIgnored;
export const loadExtensionOverrides=p=>cli('project-config',p).extensions;
export const addIncludeIgnoredPatterns=(p,items)=>cli('project-config',p,...items.flatMap(s=>['--add',s]),'--apply').added;
export const CodeGraph={openForQueries(p){return {getStats(){const {counts}=cli('--db',path.join(p,'.spannercg','spannercg.db'),'--repo','fixture','status','--json');if(!Number.isSafeInteger(counts.nodes)||!Number.isSafeInteger(counts.explicitEdges))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: missing persisted counts');return {nodeCount:counts.nodes,edgeCount:counts.explicitEdges}},close(){}}}};
export const DatabaseConnection={open(file){
    const rel=path.relative(process.env.TMPDIR,file);
    if(rel.startsWith('..')||path.isAbsolute(rel)||!file.endsWith('/.spannercg/spannercg.db'))throw Error('unexpected test archive');
    const db=new DatabaseSync(file);
    return {getDb(){return {pragma(s){
        if(s==='user_version = 4242')return db.exec('PRAGMA user_version=4242');
        if(s==='user_version')return db.prepare('PRAGMA user_version').get();
        throw Error('unexpected test pragma');
    }}},close(){db.close()}};
}};
