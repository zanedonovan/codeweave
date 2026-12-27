import {execFileSync} from 'node:child_process';
function sdk(req) {
  try {return JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,[],{input:JSON.stringify(req),encoding:'utf8',timeout:10000,maxBuffer:16*1024*1024}));}
  catch(e){throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: native core query failed: '+e.message);}
}
const deny=()=>{throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: unselected core query source API');};
export default class ForbiddenGraph {constructor(){deny();} static initSync(){deny();}}
export class ToolHandler {constructor(){deny();}}
export const LOW_CONFIDENCE_MARKER=Object.freeze({forbidden:true});
export const deriveProjectNameTokens=deny,getExploreOutputBudget=deny,getExploreBudget=deny;
export const parseQuery=input=>sdk({op:'parse',input});
export const boundedEditDistance=(input,other,budget)=>sdk({op:'distance',input,other,budget});
export const normalizeQuerySpelling=input=>sdk({op:'normalize',input});
export const splitIdentifierSegments=input=>sdk({op:'segments',input});
export const extractProseCandidates=input=>sdk({op:'prose',input});
export const normalizeProseWord=input=>sdk({op:'word',input});
export const segmentLookupVariants=input=>sdk({op:'variants',input});
export const isDistinctiveIdentifier=query=>sdk({op:'distinctive',query});
export function scorePathRelevance(path,query,projects){
  if(projects!==undefined && !(projects instanceof Set))deny();
  return sdk({op:'path',path,query,projects:[...(projects??[])]});
}
export const scanDynamicDispatch=(body,language,line)=>sdk({op:'dynamic',body,language,line});

// The unselected project-discovery imports must resolve but never execute.
export const planFrontload=deny,findIndexedSubprojectRoots=deny;
export const hasStructuralKeyword=input=>sdk({op:'keyword',input});
export const extractCodeTokens=input=>sdk({op:'tokens',input});
export const isStructuralPrompt=input=>sdk({op:'structural',input});

// Only lexical matching and snippet projection are selected. No store inputs,
// graph queries, page size or viewer behavior are provided by this shard.
export const findMatchLines=(lines,symbol)=>sdk({op:'match-lines',lines,symbol});
export const buildSnippetBlocks=(lines,indices)=>sdk({op:'snippet-blocks',lines,indices});
export const suggestSymbols=deny,searchSymbol=deny,getFileForViewer=deny;
export const buildSymbolGraph=deny,expandCallers=deny,popularSymbolHint=deny;
export const PAGE_SIZE=Object.freeze({forbidden:true});

// Exact source-only ranking path classifiers. No files are read or declared.
function classifierPath(path){
  if(typeof path!=='string'||path.length>4096||!path.split('/').every(p=>/^[A-Za-z0-9_.-]+$/.test(p)&&p!=='.'&&p!=='..'))deny();
  return path;
}
export const isGeneratedFile=path=>sdk({op:'generated-path',path:classifierPath(path)});
export const isTestFile=path=>sdk({op:'test-path',path:classifierPath(path)});
