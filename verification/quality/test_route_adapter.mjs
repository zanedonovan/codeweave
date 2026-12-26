import assert from 'node:assert/strict';
import {djangoResolver,nestjsResolver,astroResolver,drupalResolver,CodeGraph,getApplicableFrameworks,fabricViewResolver,expoModulesResolver,boundedSyntheticId} from './route_adapter.mjs';
for(const f of [nestjsResolver.detect,nestjsResolver.resolve,nestjsResolver.postExtract,astroResolver.resolve,astroResolver.claimsReference,drupalResolver.resolve,CodeGraph,getApplicableFrameworks]) {
    assert.throws(()=>f(),/UNSUPPORTED_PORTABLE_ADAPTER_OPERATION/);
}
process.env.CODEWEAVE_BODY_BINARY='/nonexistent/route-sdk-test-executable';
assert.throws(()=>nestjsResolver.detect({readFile:()=>null,getAllFiles:()=>[]}),/BROKEN_PORTABLE_ADAPTER_TRANSPORT/);
assert.throws(()=>nestjsResolver.detect({readFile:()=>true,getAllFiles:()=>[]}),/UNSUPPORTED_PORTABLE_ADAPTER_OPERATION/);
assert.throws(()=>djangoResolver.extract('urls.py','urlpatterns=[]'),/BROKEN_PORTABLE_ADAPTER_TRANSPORT/);
for(const invoke of [
    ()=>fabricViewResolver.extract('Native.ts',''),
    ()=>expoModulesResolver.extract('Native.swift',''),
    ()=>boundedSyntheticId('route','src/a.ts',1,'GET','/x')
]) assert.throws(invoke,/BROKEN_PORTABLE_ADAPTER_TRANSPORT: native route inspection failed/);
for(const fields of [
    ['route','src/a.ts',{},'GET','/x'],
    ['route','src/a.ts',1.25,'GET','/x'],
    ['route','src/a.ts',1,'GET'],
    ['route','src/a.ts',1,'GET','/x','extra']
]) assert.throws(()=>boundedSyntheticId(...fields),/unexpected identity field/);
