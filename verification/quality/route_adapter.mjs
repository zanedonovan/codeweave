import {execFileSync} from 'node:child_process';
const unavailable=()=>{throw Error('UNSUPPORTED_PORTABLE_ADAPTER_OPERATION');};
function sdk(framework,path,source='',paths=[]){
  try{return JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY,[],{input:JSON.stringify({framework,path,source,paths}),encoding:'utf8',timeout:10000,maxBuffer:4*1024*1024}));}
  catch(e){throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: native route inspection failed: '+e.message);}
}
const extractor=framework=>({extract:(p,s)=>sdk(framework,p,s)});
export const djangoResolver=extractor('django'),flaskResolver=extractor('flask'),fastapiResolver=extractor('fastapi'),playResolver=extractor('play'),astroResolver={...extractor('astro'),resolve:unavailable,claimsReference:unavailable};
export const isPlayRoutesFile=p=>sdk('isPlayRoutesFile',p),isSourceFile=p=>sdk('isSourceFile',p);
export const goResolver=extractor('go'),goframeResolver={...extractor('goframe'),detect:ctx=>sdk('declaresGoFrame','go.mod',ctx.readFile('go.mod')??'')};
// The exact audited original callbacks provide source literals, never a project root
// or a filesystem. Delegate each source observation to the held SDK.
function detectNest(ctx){
  if(!ctx||typeof ctx.readFile!=='function'||typeof ctx.getAllFiles!=='function')return unavailable();
  const test=(path,source)=>{
    if(source===null)source='';
    if(typeof source!=='string'||Buffer.byteLength(source,'utf8')>1024*1024)return unavailable();
    const result=sdk('detectNest',path,source);
    if(typeof result!=='boolean')throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: nonboolean Nest source signal');
    return result;
  };
  if(test('package.json',ctx.readFile('package.json')))return true;
  const paths=ctx.getAllFiles();
  if(!Array.isArray(paths)||paths.length>16||paths.some(p=>typeof p!=='string'||p.length>256||
      !/^(?:[A-Za-z0-9_-]+\/)*[A-Za-z0-9_-]+\.controller\.ts$/.test(p))||
      new Set(paths).size!==paths.length)return unavailable();
  for(const path of paths)if(test(path,ctx.readFile(path)))return true;
  return false;
}
export const expressResolver=extractor('express'),nestjsResolver={...extractor('nestjs'),detect:detectNest,resolve:unavailable,postExtract:unavailable},reactResolver=extractor('react');
export const springResolver=extractor('spring'),rustResolver={...extractor('rust'),resolve:unavailable},laravelResolver=extractor('laravel'),railsResolver=extractor('rails'),aspnetResolver=extractor('aspnet'),vaporResolver=extractor('vapor'),svelteResolver=extractor('svelte');
export const drupalResolver={...extractor('drupal'),detect:ctx=>sdk('detectDrupal','composer.json',ctx.readFile('composer.json')??'',ctx.getAllFiles()),claimsReference:key=>sdk('claimsDrupal','ref.php',key),resolve:unavailable};
// Source fragments only, not project registration or runtime providers.
export const fabricViewResolver=extractor('fabric'),expoModulesResolver=extractor('expo');
export function boundedSyntheticId(prefix,...parts){
  if(typeof prefix!=='string'||parts.length!==4||typeof parts[0]!=='string'||!Number.isSafeInteger(parts[1])||
      typeof parts[2]!=='string'||typeof parts[3]!=='string')
    throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: unexpected identity field');
  return sdk('boundedFrameworkId',prefix,'',parts.map(String));
}
export const CodeGraph=unavailable,getApplicableFrameworks=unavailable;
export function initGrammars(){const g=sdk('drupal','d/d.module','<?php function d_probe(){}');if(g.references.length!==1)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: PHP grammar setup unavailable');}
export function loadAllGrammars(){const g=sdk('drupal','d/d.routing.yml',"d.probe:\n  path: '/probe'\n");if(g.nodes.length!==1)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: YAML grammar setup unavailable');}
