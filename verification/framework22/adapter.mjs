import {CodeGraph as Graph} from './cli-graph.mjs';
import {createRequire} from 'node:module';import {execFileSync} from 'node:child_process';
const {DatabaseSync}=createRequire(import.meta.url)('node:sqlite');
export class CodeGraph extends Graph{
 static async init(p){return new CodeGraph(p);}
 static initSync(p){return new CodeGraph(p);}
 get db(){
   if(!this.connection){
     this.connection=new DatabaseSync(this.archive,{readOnly:true});
     this.connection.exec(`CREATE TEMP VIEW nodes AS SELECT id,name,kind,language,path AS file_path,qname AS qualified_name,start_line,end_line,json_extract(data,'$.signature') AS signature,data FROM main.node WHERE repo='suite';
     CREATE TEMP VIEW edges AS SELECT x.value data,json_extract(x.value,'$.source') AS source,json_extract(x.value,'$.target') AS target,json_extract(x.value,'$.kind') AS kind,json_extract(x.value,'$.provenance') AS provenance,json_extract(x.value,'$.line') AS line,json_extract(x.value,'$.column') AS column,json_extract(x.value,'$.metadata') AS metadata FROM main.file f,json_each(f.data,'$.edges') x WHERE f.repo='suite';`);
   }
   return{db:this.connection};
 }
 getNodesByName(n){return this.db.db.prepare('select data from nodes where name=? order by file_path,id').all(n).map(x=>JSON.parse(x.data));}
 getOutgoingEdges(id){return this.db.db.prepare('select data from edges where source=?').all(id).map(x=>JSON.parse(x.data));}
}
const sdk=input=>JSON.parse(execFileSync(process.env.FW22_SDK,[],{input:JSON.stringify(input),encoding:'utf8'}));
export function boundedSyntheticId(prefix,...parts){if(parts.some(x=>typeof x!=='string'&&!Number.isSafeInteger(x)))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: unexpected identity field');return sdk({framework:'boundedFrameworkId',path:prefix,paths:parts.map(String)});}
export const expressResolver={extract:(path,source)=>sdk({framework:'express',path,source})};
