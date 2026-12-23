import {execFileSync} from 'node:child_process';
export {default,ToolHandler} from './transport.mjs';
export function scanDynamicDispatch(body,language,line){
 return JSON.parse(execFileSync(process.env.DYNAMIC_SDK,{input:JSON.stringify({body,language,line}),encoding:'utf8'}));
}
