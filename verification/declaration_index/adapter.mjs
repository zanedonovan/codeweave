export * from './dialects.mjs';
import {CodeGraph as Graph} from './dialects.mjs';
function receipt(r) {
  for (const k of ['files','nodes','skippedUnsupported','skippedBinary','skippedOversized']) if (!Number.isSafeInteger(r[k])) throw Error('missing index receipt '+k);
  // Only for successful full publication of these initially empty stores.
  return {success:r.published,filesIndexed:r.files,nodesCreated:r.nodes,filesSkipped:r.skippedUnsupported+r.skippedBinary+r.skippedOversized};
}
export class CodeGraph extends Graph {
  static initSync(project){return new CodeGraph(project);}
  indexAll(){return receipt(super.indexAll());}
  indexFiles(paths){
    let r;try {r=this.cli('sync',this.project,...paths.flatMap(p=>['--path',p]));}
    catch(e){if(/no published|full sync required: graph database does not exist|initial full|full index|explicit index|committed snapshot/i.test(String(e.stderr)))throw Error('SourceScope: selective sync requires existing publication');throw e;}
    return receipt(r);
  }
  getFile(p){const r=this.db.db.prepare('select data from file where repo=? and path=?').get('suite',p);return r&&JSON.parse(r.data);}
  getNodesInFile(p){return this.getFile(p)?.nodes??[];}
  getChangedFiles(){return this.cli('changes',this.project);}
  sync(){const r=this.cli('sync',this.project);return {filesModified:r.sourceChanges.modified.length};}
}
