export * from './member-source.mjs';
import {CodeGraph as Graph} from './member-source.mjs';
const decode=r=> {const {metadata,...fields}=JSON.parse(r.data);return {...metadata,...fields};};
export class CodeGraph extends Graph {
 static initSync(root){return new CodeGraph(root);}
 getNodesInFile(file){return this.db.db.prepare('select data from nodes where file_path=? order by id').all(file).map(decode);}
}
export default CodeGraph;
