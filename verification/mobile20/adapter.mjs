// Adapt original query shapes only. Supplied contents are the complete source evidence.
import fs from 'node:fs'; import os from 'node:os'; import path from 'node:path'; import {execFileSync} from 'node:child_process';
import {createRequire} from 'node:module'; const {DatabaseSync}=createRequire(import.meta.url)('node:sqlite');
function syntax(operation,file,source){return JSON.parse(execFileSync(process.env.MOBILE20_SDK,{input:JSON.stringify({operation,path:file,source}),encoding:'utf8'}))}
const files=c=>c.getAllFiles().filter(f=>typeof c.readFile(f)==='string');
export const expoModulesResolver={extract:(f,s)=>syntax('expo',f,s)};
export const fabricViewResolver={extract:(f,s)=>syntax('fabric',f,s)};
export const reactNativeBridgeResolver={
 detect:c=>files(c).some(f=>syntax('react-native',f,c.readFile(f))),
 resolve(ref,c){
    const tmp=fs.mkdtempSync(path.join(os.tmpdir(),'mobile-inspect-'));let db;
    try{
       const checkout=path.join(tmp,'project');fs.mkdirSync(checkout);const archive=path.join(tmp,'index.db');
       for(const f of files(c)){
           if(f.startsWith('/')||f.includes('\\')||f.split('/').some(x=>!x||x==='.'||x==='..'))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: invalid input path');
           const dest=path.join(checkout,f);fs.mkdirSync(path.dirname(dest),{recursive:true});fs.writeFileSync(dest,c.readFile(f))
       }
       execFileSync(process.env.CODEWEAVE_BODY_BINARY,['--repo','r','--db',archive,'index',checkout],{encoding:'utf8'});
       db=new DatabaseSync(archive,{readOnly:true});
       const results=db.prepare(`select dst.id,dst.kind,dst.name,dst.path,dst.start_line from main.file fi,json_each(fi.data,'$.edges') je
          join main.node src on src.repo=fi.repo and src.id=json_extract(je.value,'$.source')
          join main.node dst on dst.repo=fi.repo and dst.id=json_extract(je.value,'$.target')
          where fi.repo='r' and src.path=? and json_extract(je.value,'$.line')=? and json_extract(je.value,'$.column')=?
          and json_extract(je.value,'$.metadata.synthesizedBy')='mobile-native-call' and json_extract(je.value,'$.kind')=?`).all(ref.filePath,ref.line,ref.column,ref.referenceKind)
          .filter(v=>v.name===ref.referenceName.split('.').at(-1));
       if(results.length!==1)return null;
       const x=results[0];const actual=c.getNodesInFile(x.path).filter(n=>n.kind===x.kind&&n.name===x.name&&n.startLine===x.start_line);
       return {targetNodeId:actual.length===1?actual[0].id:x.id,resolvedBy:'framework'};
    } finally {db?.close();fs.rmSync(tmp,{recursive:true,force:true})}
 }
};
export class CodeGraph {static init(){throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION: unrelated E2E group')}}
