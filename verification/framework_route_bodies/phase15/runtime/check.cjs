// Type-checked project, real published libraries. No HTTP listener or real browser.
const assert=require('node:assert/strict'),{JSDOM}=require('jsdom');
const dom=new JSDOM('<div></div>',{url:'https://local.invalid/dashboard'});
global.window=dom.window;global.document=dom.window.document;
require('reflect-metadata');
const {PATH_METADATA,METHOD_METADATA}=require('@nestjs/common/constants'),{RequestMethod}=require('@nestjs/common');
const {Health,Ambiguous}=require('./out/controller');
const {makeRouter}=require('./out/data');
(async()=>{
 const proto=Health.prototype, prefix=Reflect.getMetadata(PATH_METADATA,Health);
 const path=Reflect.getMetadata(PATH_METADATA,proto.ready),method=Reflect.getMetadata(METHOD_METADATA,proto.ready);
 assert.equal(prefix,'v1');assert.equal(path,'ready');assert.equal(method,RequestMethod.GET);
 assert.equal(Reflect.getMetadata(METHOD_METADATA,()=>{}),undefined);
 assert.equal(Reflect.getMetadata(PATH_METADATA,Ambiguous.prototype.ambiguous),'actual-value');
 const router=makeRouter();const component=() => router.state.matches.at(-1)?.route.element?.type?.name;
 assert.equal(component(),'View');
 await router.navigate('/login');assert.equal(component(),'View');
 await router.navigate('/absent');assert.equal(Object.values(router.state.errors??{})[0]?.status,404);
 router.dispose();dom.window.close();
 console.log(JSON.stringify({nest:{prefix,path,method:'GET',stackedDecoratorsOverrideStaticPath:'actual-value',scope:'official decorator metadata; no Nest server'},router:{paths:['/dashboard','/login'],component:'View',absent:404,scope:'official data router + in-process DOM; no server or rendering'}}));
})().catch(err=>{console.error(err);process.exitCode=1;});
