import assert from 'node:assert/strict';
import {mkdtempSync,mkdirSync,writeFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';import {join} from 'node:path';
import {load_config} from './node_modules/@sveltejs/kit/src/core/config/index.js';
import create from './node_modules/@sveltejs/kit/src/core/sync/create_manifest_data/index.js';
import {compile} from 'svelte/compiler';
const root=mkdtempSync(join(tmpdir(),'kit-source-control-'));const put=(p,v)=>{mkdirSync(join(root,...p.split('/').slice(0,-1)),{recursive:true});writeFileSync(join(root,p),v)};
const body='<script>export let data;</script>\n<h1>{data.title}</h1>';
const rune='<script>let { data } = $props();</script>\n<h1>{data.title}</h1>';
// No vite build, server, adapter, project config, loader invocation or page evaluation.
try{
  for(const [route,comp,ext]of [['login',body,'js'],['register',rune,'ts']]){
    put('src/routes/'+route+'/+page.svelte',comp);put('src/routes/'+route+'/+page.server.'+ext,'export function load(){return {title:"demo"}}');
    const code=compile(comp,{generate:'server',filename:'+page.svelte'});assert(code.js.code.length>0);
  }
  const config=await load_config({cwd:root});const manifest=()=>create({cwd:root,config}).routes.filter(r=>r.leaf?.component).map(r=>[r.id,r.leaf.component,r.leaf.server]);
  const routes=manifest();assert.deepEqual(routes,[['/login','src/routes/login/+page.svelte','src/routes/login/+page.server.js'],['/register','src/routes/register/+page.svelte','src/routes/register/+page.server.ts']]);
  put('src/routes/login/+page.server.ts','export function load(){}');assert.throws(manifest,/Multiple server page module files found/);
  config.kit.files.routes=join(root,'alternative');assert.deepEqual(manifest(),[]);
  console.log(JSON.stringify({routes,duplicate:'rejected',override:'original pages not discovered',pageCompile:['legacy prop','runes prop'],scope:'official scanner and Svelte component compiler; no project code runs'}));
}finally{rmSync(root,{recursive:true,force:true});}
