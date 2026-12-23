import {execFileSync} from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {CodeGraph as Base,scanDirectory} from './cli-core.mjs';
export {scanDirectory};
const fail = reason => { throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: '+reason); };
function invoke(exe, args, stdin) {
  try {return JSON.parse(execFileSync(exe,args,{encoding:'utf8',timeout:15000,input:stdin}));}
  catch(e) {fail(e.message);}
}
const binary=process.env.CODEWEAVE_BODY_BINARY;
export function validateProjectPath(p) {
  const {allowed, reason}=invoke(binary,['check-root',p]);
  if(allowed===true && reason===null)return null;
  if(allowed===false && typeof reason==='string')return reason;
  fail('inconsistent checkout decision');
}
export const unsafeIndexRootReason=validateProjectPath;
export function isSourceFile(p) {
  const r=invoke(path.join(path.dirname(binary),'extract-probe'),[],JSON.stringify({op:'detect',path:p,source:''}));
  if(r.language!==null && typeof r.language!=='string')fail('no detector result');
  return r.language!==null;
}
export class CodeGraph extends Base {
  static initSync(project,options={}) {
    if(options.config!==undefined)fs.writeFileSync(path.join(project,'spannercg.json'),JSON.stringify(options.config),{flag:'wx'});
    return new CodeGraph(project);
  }
  indexAll(){return this.cli('index',this.project,'--store-source');}
  getNodesByKind(kind) {
    return this.getFiles().flatMap(f=>{
      const r=this.cli('node','--file',f.path,'--symbols-only');
      if(r.file!==f.path || r.truncated!==false || !Array.isArray(r.nodes))fail('incomplete file symbols');
      return r.nodes.filter(n=>n.kind===kind);
    });
  }
  getCode(id) {
    const r=this.cli('node',id,'--include-code');
    if(r.truncated || !Array.isArray(r.nodes))fail('invalid or incomplete node result');
    // CLI accepts an ID or a name. The library function being measured is by ID only.
    const n=r.nodes.find(n=>n.id===id);
    if(!n)return null;
    if(n.code?.available===false)return null;
    if(n.code?.origin!=='indexedSnapshot'||typeof n.code.text!=='string'||n.code.byteTruncated)fail('source is not the whole retained slice');
    return n.code.text;
  }
}
export default CodeGraph;
// The original helper accepts path strings. The public affected query classifies
// changed paths (including missing/deleted paths) independently of a graph hit.
export function isTestFile(p) {
  const project=fs.mkdtempSync(path.join(os.tmpdir(),'role-project-')),g=Base.initSync(project);
  try{
    fs.writeFileSync(path.join(project,'anchor.ts'),'export const anchor=1;\n');
    g.indexAll();
    const r=g.cli('affected',p);
    if(r.truncated||r.changedFiles.length!==1||r.changedFiles[0]!==p||!Array.isArray(r.affectedTests))fail('affected result');
    return r.affectedTests.includes(p);
  } finally {g.close();fs.rmSync(project,{recursive:true,force:true});}
}
// Imports belonging to other describes must never simulate a passing operation.
const unused=()=>{throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION');};
export {unused as FileLock,unused as validatePathWithinRoot};
