export * from './dialects.mjs';
import {CodeGraph as Graph} from './dialects.mjs';
import {createRequire} from 'node:module';
const {DatabaseSync}=createRequire(import.meta.url)('node:sqlite');
const decode=row=>{if(!row)return; const {metadata,...fields}=JSON.parse(row.data);return {...metadata,...fields};};
export class CodeGraph extends Graph {
 static initSync(root){return new CodeGraph(root);}
 static async init(root){return new CodeGraph(root);}
 get db(){
   if(!this.connection){
     this.connection=new DatabaseSync(this.archive,{readOnly:true});
     this.connection.exec(`CREATE TEMP VIEW nodes AS SELECT id,path AS file_path,name,kind,
       json_extract(data,'$.metadata.decorators') decorators,json_extract(data,'$.docstring') docstring,
       json_extract(data,'$.signature') signature,data FROM main.node WHERE repo='suite';
       CREATE TEMP VIEW edges AS SELECT x.value data,json_extract(x.value,'$.source') source,
       json_extract(x.value,'$.target') target,json_extract(x.value,'$.kind') kind,
       json_extract(x.value,'$.metadata') metadata FROM main.file f,json_each(f.data,'$.edges') x WHERE f.repo='suite';`);
   }
   return {db:this.connection};
 }
 getNodesByName(n){return this.db.db.prepare('select data from nodes where name=? order by file_path,id').all(n).map(decode);}
 getNode(id){return decode(this.db.db.prepare('select data from nodes where id=?').get(id));}
 getOutgoingEdges(id){return this.db.db.prepare('select data from edges where source=?').all(id).map(r=>JSON.parse(r.data));}
 getIncomingEdges(id){return this.db.db.prepare('select data from edges where target=?').all(id).map(r=>JSON.parse(r.data));}
}
export default CodeGraph;
