// The adapter only transports actual commands on the private fixture checkout.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {spawnSync} from 'node:child_process';
export function requireFact(ok,message){if(!ok)throw Error('BROKEN_CHECKOUT_TRANSPORT: '+message)}
export function fixtureRoot(root){
 const tmp=fs.realpathSync(os.tmpdir()),canonical=fs.realpathSync(root),rel=path.relative(tmp,canonical);
 requireFact(path.isAbsolute(root)&&canonical===root&&rel&& !rel.startsWith('../')&&rel!=='..'&&!path.isAbsolute(rel)
   &&fs.statSync(canonical).isDirectory(),'foreign fixture root');
 return canonical;
}
export function invoke(args){
 requireFact(typeof process.env.CODEWEAVE_BODY_BINARY==='string'&&path.isAbsolute(process.env.CODEWEAVE_BODY_BINARY),'missing private executable');
 const r=spawnSync(process.env.CODEWEAVE_BODY_BINARY,args,{encoding:'utf8',timeout:45000,maxBuffer:8*1024*1024});
 if(r.error||r.signal||!Number.isInteger(r.status))throw Error('BROKEN_CHECKOUT_TRANSPORT: '+String(r.error||r.signal||'missing exit status'));
 // A successfully launched child returning nonzero is not a spawn failure.
 // The unstructured CLI error does not prove a specific product disposition.
 if(r.status!==0)throw Error('CHECKOUT_CLI_NONZERO: exit '+r.status+': '+String(r.stderr));
 try{return JSON.parse(r.stdout)}catch{throw Error('BROKEN_CHECKOUT_TRANSPORT: invalid JSON')}
}
export function transport(action){
 try{return action()}catch(error){
  if(error instanceof Error&&/^(BROKEN_CHECKOUT_TRANSPORT|UNSUPPORTED_CHECKOUT_DIRECTORY_EXPORT|CHECKOUT_CLI_NONZERO)(?::|$)/.test(error.message))throw error;
  throw Error('BROKEN_CHECKOUT_TRANSPORT: '+String(error));
 }
}
export function pathValue(p){
 requireFact(typeof p==='string'&&p.length>0&&p.length<=4096&&!p.includes('\\')&&!path.posix.isAbsolute(p)
    &&p.replace(/\/$/,'').split('/').every(s=>s&&s!=='.'&&s!=='..'),'invalid relative fixture path');
 return p;
}
export function fileRoster(r){
 requireFact(r.repo==='r'&&r.truncated===false&&Array.isArray(r.files)&&r.files.length<=128,'incomplete file roster');
 const seen=new Set();
 for(const f of r.files){pathValue(f.path);requireFact(!seen.has(f.path),'duplicate published file');seen.add(f.path)}
 return r;
}
export class PrivateIndex{
 constructor(root){this.root=fixtureRoot(root);this.work=fs.mkdtempSync(path.join(os.tmpdir(),'checkout-index-'));this.db=path.join(this.work,'native.sqlite')}
 cli(...args){fixtureRoot(this.root);return invoke(['--db',this.db,'--repo','r','--json',...args])}
 destroy(){fs.rmSync(this.work,{recursive:true,force:true})}
 indexAll(){return this.cli('index',this.root)}
 files(){
  return fileRoster(this.cli('files','--format','flat'));
 }
}
