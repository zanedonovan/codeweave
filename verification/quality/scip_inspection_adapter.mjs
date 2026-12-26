// Verification only: exact public Rust SDK requests, no SCIP decoding in JS.
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import {execFileSync} from 'node:child_process';
const deny=()=>{throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: unselected SCIP API');};
const fail=()=>{throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: invalid SCIP subject/input');};
function executable(name) {
  const x=process.env[name];
  if(typeof x!=='string'||!path.isAbsolute(x))fail();
  let s;try{if(fs.realpathSync(x)!==x)fail();s=fs.lstatSync(x);}catch{fail();}
  if(!s.isFile()||s.nlink!==1)fail();
  return x;
}
function sdk(req) {
  const exe=executable('CODEWEAVE_SCIP_PROBE');
  if(exe===executable('CODEWEAVE_BODY_BINARY'))fail();
  const input=JSON.stringify(req);
  if(Buffer.byteLength(input)>262144)fail();
  let raw;
  try {
    raw=execFileSync(exe,[],{input,encoding:'utf8',timeout:15000,maxBuffer:2*1024*1024,stdio:['pipe','pipe','pipe']});
  } catch(e) {
    // Preserve the actual deterministic conflicting-document refusal. It is
    // not a matcher failure and receives no qualification in the original L218.
    if(req.operation==='documents'&&e.status===1&&!e.signal&&!e.stdout&&
       typeof e.stderr==='string'&&/^Error: conflicting SCIP documents for b\.ts\n$/.test(e.stderr))
      throw Error(e.stderr.trim());
    throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: native SCIP SDK failed');
  }
  try{return JSON.parse(raw);}catch{fail();}
}
function descriptor(s) {
  if(typeof s!=='string'||Buffer.byteLength(s)>65536)fail();
  return s;
}
export const parseSymbolName=s=>sdk({operation:'descriptor',descriptor:descriptor(s)});
export const parseScipSymbol=s=>sdk({operation:'header',descriptor:descriptor(s)});
export function symbolHash(s) {
  const b=sdk({operation:'group-digest',descriptor:descriptor(s)});
  if(!Array.isArray(b)||b.length!==32||b.some(x=>!Number.isInteger(x)||x<0||x>255))fail();
  return Buffer.from(b);
}
function inputPaths(p) {
  const xs=Array.isArray(p)?p:[p],root=fs.realpathSync(os.tmpdir());
  if(xs.length<1||xs.length>16||new Set(xs).size!==xs.length)fail();
  for(const x of xs) {
    if(typeof x!=='string'||!path.isAbsolute(x)||path.normalize(x)!==x||
       !x.startsWith(root+path.sep)||path.extname(x)!=='.scip'||fs.realpathSync(x)!==x)fail();
    const st=fs.lstatSync(x);
    if(!st.isFile()||st.nlink!==1||st.size>1024*1024)fail();
  }
  return xs;
}
export const loadScipDocuments=p=>sdk({operation:'documents',paths:inputPaths(p)});
export const applyScipOverlay=deny;
export const validateScipInputs=deny;
export class CodeGraph {constructor(){deny();} static init(){deny();}}
let bootstrapComplete=false;
// Upstream suite activates grammars in beforeAll. The selected native wire
// bodies use no parser, but prove the actual held TypeScript grammar once.
export function initGrammars() {
  const cli=executable('CODEWEAVE_BODY_BINARY');
  if(cli===executable('CODEWEAVE_SCIP_PROBE'))fail();
  const work=fs.mkdtempSync(path.join(fs.realpathSync(os.tmpdir()),'scip-native-bootstrap-'));
  try {
    const source=path.join(work,'source'),db=path.join(work,'archive.sqlite');
    fs.mkdirSync(source);fs.writeFileSync(path.join(source,'proof.ts'),'export function proof() {}\n',{flag:'wx'});
    const output=execFileSync(cli,['--db',db,'--repo','r','index',source],
      {encoding:'utf8',timeout:45000,maxBuffer:2*1024*1024,stdio:['ignore','pipe','pipe']});
    JSON.parse(output);
    const g=sdk({operation:'graph',archive:db,repo:'r'});
    if(typeof g.revision!=='string'||!Array.isArray(g.nodes)||!Array.isArray(g.edges)||
       !g.nodes.some(n=>n.filePath==='proof.ts'&&n.name==='proof'&&n.kind==='function'))fail();
    bootstrapComplete=true;
  } finally {fs.rmSync(work,{recursive:true,force:true});}
}
// This is the selected TypeScript parser proof, not an all-language load claim.
export function loadAllGrammars(){if(!bootstrapComplete)fail();}
