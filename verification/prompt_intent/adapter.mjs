// No interpreted search or keyword matching in this transport.
import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path'; import {execFileSync} from 'node:child_process';
const run=(op,text,...rest)=>JSON.parse(execFileSync(process.env.HOOK_PROBE,[op,text,...rest],{encoding:'utf8',timeout:15000}));
export const extractProseCandidates=v=>run('words',v),hasStructuralKeyword=v=>run('keyword',v),extractCodeTokens=v=>run('tokens',v),isStructuralPrompt=v=>run('structural',v);
export class CodeGraph {
 static init(root){return new CodeGraph(root)}
 constructor(root){this.root=root;this.tmp=fs.mkdtempSync(path.join(os.tmpdir(),'hook-archive-'));this.db=path.join(this.tmp,'index.sqlite');this.repo='fixture'}
 indexAll(){execFileSync(process.env.CODEWEAVE_BODY_BINARY,['--db',this.db,'--repo',this.repo,'index',this.root],{timeout:45000,stdio:'pipe'})}
 getSegmentMatches(words){return run('vocab',JSON.stringify(words),this.db,this.repo)}
 destroy(){fs.rmSync(this.tmp,{recursive:true,force:true})}
}
