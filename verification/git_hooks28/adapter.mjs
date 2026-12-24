// Transport only. Original test bodies and literal assertions are unchanged.
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
export const DEFAULT_SYNC_HOOKS=['post-commit','post-merge','post-checkout'];
const cli=process.env.CODEWEAVE_BODY_BINARY;
function target(root){
  const checkout=fs.realpathSync(root);
  return [checkout,path.join(checkout,'.git','verification.sqlite3')];
}
function command(root,action,hooks,apply){
  const [checkout,db]=target(root);
  const a=['--json','--db',db,'--repo','fixture','git-hooks',checkout,'--action',action,...hooks.flatMap(h=>['--hook',h])];
  if(apply)a.push('--apply');
  return JSON.parse(execFileSync(cli,a,{cwd:checkout,encoding:'utf8',timeout:45000,stdio:['ignore','pipe','pipe']}));
}
function fixture(root){
  const [checkout,db]=target(root);
  if(!fs.existsSync(path.join(checkout,'.git')) || fs.existsSync(db))return;
  // A native installer deliberately requires a real prior checkout publication.
  // This is additional fixture setup, not an expected-return simulation.
  execFileSync(cli,['--db',db,'--repo','fixture','index',checkout],{cwd:checkout,timeout:45000,stdio:'ignore'});
}
export function installGitSyncHook(root,hooks=DEFAULT_SYNC_HOOKS){
  fixture(root);
  return command(root,'install',hooks,true);
}
export function removeGitSyncHook(root,hooks=DEFAULT_SYNC_HOOKS){
  const result=command(root,'remove',hooks,true);
  return {...result,installed:result.changed??[]};
}
export function isSyncHookInstalled(root,hooks=DEFAULT_SYNC_HOOKS){
  return command(root,'status',hooks,false).installed.length>0;
}
export function isGitRepo(root){
  return command(root,'status',DEFAULT_SYNC_HOOKS,false).hooksDir!==null;
}
