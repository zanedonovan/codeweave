import {execFileSync} from 'node:child_process';
function field(root,key) {
    let v;
    try{v=JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,['project-config',root],{encoding:'utf8',timeout:30000,stdio:['ignore','pipe','pipe']}));}
    catch(e){if(!Number.isInteger(e.status)||e.status===0)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: CLI JSON unavailable');throw Error('native policy refused: '+String(e.stderr).trim().split('\n')[0]);}
    if(!Object.hasOwn(v,key))throw Error('native inspector does not expose '+key);
    return v[key];
}
export const loadExtensionOverrides=p=>field(p,'extensions');
export const loadIncludePatterns=p=>field(p,'include');
export const loadExcludePatterns=p=>field(p,'exclude');
export const loadIncludeIgnoredPatterns=p=>field(p,'includeIgnored');
export const clearProjectConfigCache=()=>{}; // each read invokes an actual new process
