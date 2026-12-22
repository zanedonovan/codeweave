// Transport only. Do not format Markdown, create a symbol note or infer missing rows here.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {execFileSync} from 'node:child_process';
const binary=process.env.CODEWEAVE_BODY_BINARY;
export default class CodeGraph{
    static initSync(root){return new CodeGraph(root);}
    constructor(root){this.root=root;this.temp=fs.mkdtempSync(path.join(os.tmpdir(),'file-symbol-adapter-'));this.db=path.join(this.temp,'graph.db');}
    async indexAll(){execFileSync(binary,['--db',this.db,'--repo','r','index',this.root,'--store-source'],{stdio:['ignore','pipe','pipe']});}
    close(){fs.rmSync(this.temp,{recursive:true,force:true});}
    destroy(){this.close();}
}
export class ToolHandler{
    constructor(cg){this.cg=cg;}
    async execute(name,args){
        const raw=execFileSync('python3',[process.env.CODEWEAVE_FILE_BRIDGE,binary,this.cg.db,this.cg.root,name],{input:JSON.stringify(args),encoding:'utf8'});
        return JSON.parse(raw);
    }
    async findAllSymbols(cg,symbol){
        const response=await this.execute('spannercg_node',{symbol,includeCode:false});
        return JSON.parse(response.content[0].text);
    }
    async findSymbolMatches(cg,symbol){return (await this.findAllSymbols(cg,symbol)).nodes;}
    closeAll(){}
}
