import {CodeGraph as Base} from './cli-core.mjs';
import {createRequire} from 'node:module';
const {DatabaseSync}=createRequire(import.meta.url)('node:sqlite');
export class CodeGraph extends Base {
  static async init(path){return new CodeGraph(path);}
  get db() {
    if(!this.connection){
      this.connection=new DatabaseSync(this.archive,{readOnly:true});
      this.connection.exec(`CREATE TEMP VIEW nodes AS SELECT id,name,kind,language,path AS file_path,qname AS qualified_name,start_line,end_line,json_extract(data,'$.signature') AS signature,data FROM main.node WHERE repo='suite';
        CREATE TEMP VIEW edges AS SELECT x.value data,json_extract(x.value,'$.source') AS source,json_extract(x.value,'$.target') AS target,json_extract(x.value,'$.kind') AS kind,json_extract(x.value,'$.provenance') AS provenance,json_extract(x.value,'$.line') AS line,json_extract(x.value,'$.column') AS column,json_extract(x.value,'$.metadata') AS metadata FROM main.file f,json_each(f.data,'$.edges') x WHERE f.repo='suite';`);
    }
    return {db:this.connection};
  }
}
