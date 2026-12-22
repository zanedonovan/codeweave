// Dev-only: unchanged Vitest asks for original-shaped SQL tables. All data below
// comes from the actual Rust graph, including edge metadata rather than labels in JS.
import {CodeGraph as Base} from './cli-core.mjs';
import {createRequire} from 'node:module'; const {DatabaseSync}=createRequire(import.meta.url)('node:sqlite');
import {spawn} from 'node:child_process';
import readline from 'node:readline';
export class CodeGraph extends Base {
  static init(project){return new CodeGraph(project);}
  constructor(project) {super(project);this.queries=this;this.resolver={context:this};}
  indexAll(){return this.cli('index',this.project,'--store-source');}
  get db() {
    if(!this.connection){
      this.connection=new DatabaseSync(this.archive,{readOnly:true});
      this.connection.exec(`CREATE TEMP VIEW nodes AS SELECT id,name FROM main.node WHERE repo='suite';
        CREATE TEMP VIEW edges AS SELECT
          json_extract(e.value,'$.source') AS source,
          json_extract(e.value,'$.target') AS target,
          json_extract(e.value,'$.metadata') AS metadata
        FROM main.file f,json_each(f.data,'$.edges') e WHERE f.repo='suite';`);
    }
    return {db:this.connection};
  }
}
export async function cFnPointerDispatchEdges(queries, context, onYield, onFraction) {
  if(queries!==context||!(context instanceof CodeGraph))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: unexpected inspection context');
  if(!process.env.CODEWEAVE_C_OBSERVER)throw Error('NATIVE_CAPABILITY_UNAVAILABLE: genuine C dispatch observer not present in this frozen binary');
  const p=spawn(process.env.CODEWEAVE_C_OBSERVER,[context.archive,'suite'],{stdio:['ignore','pipe','pipe']});
  let error='';p.stderr.setEncoding('utf8');p.stderr.on('data',s=>{error+=s;});const finished=new Promise((resolve,reject)=>{p.once('error',reject);p.once('close',code=>resolve(code));});
  let result;let observed=0;let previousTotal;
  for await (const line of readline.createInterface({input:p.stdout,crlfDelay:Infinity})) {
    const f=JSON.parse(line);
    if(f.kind==='progress'){
      if(result||!Number.isSafeInteger(f.scanned)||!Number.isSafeInteger(f.total)||f.scanned<=observed||f.total<=0||f.scanned>f.total||(previousTotal!==undefined&&f.total!==previousTotal))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: invalid progress frame');
      observed=f.scanned;previousTotal=f.total;if(onFraction)onFraction(f.scanned/f.total);await onYield();
    }else if(f.kind==='result'&&result===undefined&&Array.isArray(f.edges)){result=f.edges;}
    else throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: invalid native C observation');
  }
  if(await finished!==0||result===undefined||previousTotal!==undefined&&observed!==previousTotal)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: failed or incomplete observer '+error);
  return result;
}
