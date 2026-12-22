// No header, client ID, expected assertion, or buffer normalization.
import {spawnSync} from "node:child_process";
function call(data){
  const r=spawnSync(process.env.CODEWEAVE_TOML_PROBE,[],{input:JSON.stringify(data),encoding:"utf8",timeout:10000});
  if(r.error||r.signal)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: probe failed');
  if(r.status!==0)throw Error('Native TOML editor refused input: '+r.stderr.slice(0,160));
  return JSON.parse(r.stdout);
}
export function buildTomlTable(header,{command,args}){return call({op:'build',header,command,args});}
export function upsertTomlTable(file,header,block){return call({op:'upsert',file,header,block});}
export function removeTomlTable(file,header){return call({op:'remove',file,header});}
