export * from './member-source.mjs';
import {CodeGraph as Graph} from './member-source.mjs';
export class CodeGraph extends Graph {
 static async init(root){return new CodeGraph(root);}
 get db(){
   const graph=super.db;
   if(!this.hasQualifiedName){
     graph.db.exec(`DROP VIEW temp.nodes; CREATE TEMP VIEW nodes AS SELECT id,path AS file_path,name,kind,
       json_extract(data,'$.qualifiedName') qualified_name,data FROM main.node WHERE repo='suite'`);
     this.hasQualifiedName=true;
   }
   return graph;
 }
}
