// Test transport only. No configuration edits, directory creation, key renaming, or fake clients.
import fs from 'node:fs';
import path from 'node:path';
import {spawnSync} from 'node:child_process';
const binary=process.env.CODEWEAVE_BODY_BINARY;
function invoke(...args){
  const r=spawnSync(binary,['--db',path.join(process.env.TMPDIR,'scoped-graph.sqlite'),'--repo','profile-smoke',...args],{encoding:'utf8',timeout:15000});
  if(r.error || r.signal) throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: CLI did not finish');
  if(r.status!==0) throw Error('NATIVE_ACTION_REFUSED: '+r.stderr.split('\n').filter(Boolean).slice(0,2).join(' '));
  try{return JSON.parse(r.stdout)}catch{throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: non-JSON result')}
}
const list=(select)=>invoke('client-list','--select',select);
const registry=list('all');
function target(id){
  const supported=(loc)=>registry.profileLocations[id]?.includes(loc)===true;
  const profile=(loc)=>{
    if(!supported(loc)) throw Error('NATIVE_ACTION_REFUSED: no documented profile discovery for this client/location');
    return invoke('client-profile','--client',id,'--profile-root',fs.realpathSync(process.env.HOME));
  };
  function edit(action,loc){
    const p=profile(loc);
    if(process.env.CODEWEAVE_BODY_PREPARE==='explicit' && action==='install') {
      const prep=invoke('prepare-client-dir','--client',id,'--profile-root',fs.realpathSync(process.env.HOME),'--apply');
      if(prep.config!==p.target||prep.configWritten)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: unexpected preparation result');
    }
    const r=invoke(action,'--client',id,'--target',p.target,'--apply');
    if(r.target!==p.target||r.written!==r.changeNeeded||r.mode!=='apply')throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: conflicting CLI effect report');
    return {files:[{path:p.target,action:r.written?(action==='uninstall'?'removed':p.exists?'updated':'created'):'unchanged'}]};
  }
  return {id,supportsLocation:supported,describePaths(loc){return [profile(loc).target]},
    detect(loc){const p=profile(loc);return {alreadyConfigured:p.entryState==='matching',configPath:p.target};},
    install(loc){return edit('install',loc)},uninstall(loc){return edit('uninstall',loc)},
    printConfig(loc){return profile(loc).template}};
}
export const ALL_TARGETS=registry.clients.map(target);
export const getTarget=(id)=>ALL_TARGETS.find(t=>t.id===id);
export const resolveTargetFlag=(s)=>list(s).clients.map(getTarget);
