import fs from 'node:fs';
import path from 'node:path';
import Graph,{ToolHandler} from './native_stdio.mjs';
export {ToolHandler};
export default class CapturedGraph extends Graph {
  static initSync(root){return new CapturedGraph(root)}
  indexAll(){
    super.indexAll();
    const isBlast=fs.existsSync(path.join(this.root,'src/feature.test.ts'));
    const untracked=process.env.CODEWEAVE_IMPACT_CAPTURE;
    if(!untracked)throw Error('capture directory required');
    const target=path.join(untracked,isBlast?'blast':'ranking');
    if(fs.existsSync(target))return;
    if(!isBlast&&!fs.existsSync(path.join(this.root,'api/item/service.ts')))throw Error('unknown fixture');
    for(const dir of (isBlast?['src']:['app','api']))fs.cpSync(path.join(this.root,dir),path.join(target,dir),{recursive:true});
  }
}
