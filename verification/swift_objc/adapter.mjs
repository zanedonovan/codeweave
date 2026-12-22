// Verification transport. No name conversion, fake target, confidence, scope or owner is synthesized in JS.
import {execFileSync} from 'node:child_process';
function sdk(req){try{return JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,[],{input:JSON.stringify(req),encoding:'utf8',timeout:10_000,maxBuffer:512*1024}));}catch{throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: native Swift/ObjC API failed');}}
export const objcSelectorForSwiftMethod=(base,labels,explicit)=>sdk({op:'method',base,labels,explicit});
export const objcSelectorForSwiftInit=(labels,locals,explicit)=>sdk({op:'init',labels,locals,explicit});
export const objcAccessorsForSwiftProperty=(name,explicit)=>sdk({op:'property',name,explicit,writable:true}); // name-only upstream helper asks for *both* potential accessor names
export const swiftBaseNamesForObjcSelector=selector=>sdk({op:'names',selector});
export const detectExplicitObjcName=source=>sdk({op:'attribute',source});
export const isObjcExposed=source=>sdk({op:'exposed',source});
export const swiftObjcBridgeResolver={
  detect:ctx=>sdk({op:'detect',paths:ctx.getAllFiles()}),
  claimsReference:name=>sdk({op:'claims',name}),
  resolve:(reference,ctx)=>{
    // Original context mock exposes source slices but no receiver identity
    // or caller graph. Neither fake file-qualified ids nor fixture titles
    // can supply one. Pass observable source only; let the production SDK decide.
    const paths=new Set([...ctx.getAllFiles(),reference.filePath]); const sources=Object.fromEntries([...paths].map(p=>[p,ctx.readFile(p)]));
    const observed=Object.fromEntries([...paths].map(p=>[p,ctx.getNodesInFile(p)]));
    return sdk({op:'lookup',reference,sources,observed,ownerId:reference.receiverOwnerId,classMember:reference.classMember});
  }
};
