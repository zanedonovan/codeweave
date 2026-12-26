import {execFileSync} from 'node:child_process';
function sdk(request){
  try{return JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,[],{input:JSON.stringify(request),encoding:'utf8',timeout:10000,maxBuffer:16*1024*1024}));}
  catch(e){throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: native source utility failed: '+e.message);}
}
export const objcSelectorForSwiftMethod=(base,labels,explicit)=>sdk({op:'swift-method',base,labels,explicit});
export const objcSelectorForSwiftInit=(labels,locals,explicit)=>sdk({op:'swift-init',labels,locals,explicit});
// Original name-only helper returns both possible getter/setter spellings, not actual property writability.
export const objcAccessorsForSwiftProperty=(name,explicit)=>sdk({op:'swift-property',name,explicit,writable:true});
export const swiftBaseNamesForObjcSelector=selector=>sdk({op:'swift-names',selector});
export const detectExplicitObjcName=source=>sdk({op:'swift-attribute',source});
export const isObjcExposed=source=>sdk({op:'swift-exposed',source});
export function stripCommentsForRegex(source,language){
  const response=sdk({op:'source-mask',source,language});
  if(!response||Object.keys(response).length!==1||!Object.hasOwn(response,'projection'))throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: invalid mask response');
  if(response.projection===null)throw Error('NativeProjectionUnavailable: '+language);
  if(typeof response.projection!=='string')throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: invalid mask projection');
  return response.projection;
}
