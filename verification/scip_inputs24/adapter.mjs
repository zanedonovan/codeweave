// Adapt only actual native operations. No mock remote coverage, JS worker codec,
// callbacks on behalf of the library, mutable SQL writer, or synthetic positive result.
import fs from 'node:fs';import os from 'node:os';import path from 'node:path';import {spawnSync} from 'node:child_process';
const homes=new Map();
function query(binary,args,stdin) {
 const r=spawnSync(binary,args,{input:stdin,encoding:'utf8',timeout:45000,stdio:['pipe','pipe','pipe']});
 if(r.error||!Number.isInteger(r.status))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: '+String(r.error));
 if(r.status)throw Error('NATIVE_REFUSED: '+r.stderr.trim());return JSON.parse(r.stdout);
}
const sdk=input=>query(process.env.SCIP24_SDK,[],JSON.stringify(input));
export const parseScipSymbol=descriptor=>sdk({operation:'header',descriptor});
export const symbolHash=descriptor=>Buffer.from(sdk({operation:'group-digest',descriptor}));
export const validateScipInputs=paths=>sdk({operation:'inputs',paths:Array.isArray(paths)?paths:[paths]});
export class CodeGraph{
 static async init(root){return new CodeGraph(root)}
 static async open(root){if(!homes.has(root))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: missing native archive');return new CodeGraph(root)}
 constructor(root){this.root=root;if(!homes.has(root))homes.set(root,fs.mkdtempSync(path.join(os.tmpdir(),'scip24-db-')));this.archive=path.join(homes.get(root),'graph.sqlite');}
 async indexAll(o={}){return this.run('index',o)}
 async sync(o={}){return this.run('sync',o)}
 run(op,o){let args=['--json','--db',this.archive,'--repo','r',op,this.root];
 for(let p of o.scipIndexPath?(Array.isArray(o.scipIndexPath)?o.scipIndexPath:[o.scipIndexPath]):[])args.push('--scip',p);
 return query(process.env.CODEWEAVE_BODY_BINARY,args);
 }
 destroy(){} // Every public CLI invocation closes its own DB. Per-run private temp cleans up.
}
export async function initGrammars(){ // The native process has statically linked grammars.
 const f=fs.mkdtempSync(path.join(os.tmpdir(),'scip24-grammar-'));try{fs.writeFileSync(path.join(f,'proof.ts'),'export const ok=1;\n');const s=await new CodeGraph(f).indexAll();if(s.extracted!==1)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: grammar initialization');}finally{fs.rmSync(f,{recursive:true,force:true})}
}
export const loadAllGrammars=initGrammars;
// Merely declared so Vite can import the unmodified suite. These operations are
// excluded from the native lane; any accidental invocation fails the harness.
const outside=()=>{throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: host-only API invoked');};
export const getCodeGraphDir=outside, FileLock=outside, ScipGuardError=outside, isScipGuardError=outside, assertScipRunPolicy=outside;
