import assert from 'node:assert/strict';
import {djangoResolver,nestjsResolver,astroResolver,drupalResolver,CodeGraph,getApplicableFrameworks} from './route_adapter.mjs';
for(const f of [nestjsResolver.detect,nestjsResolver.resolve,nestjsResolver.postExtract,astroResolver.resolve,astroResolver.claimsReference,drupalResolver.resolve,CodeGraph,getApplicableFrameworks]) {
    assert.throws(()=>f(),/UNSUPPORTED_PORTABLE_ADAPTER_OPERATION/);
}
process.env.CODEWEAVE_BODY_BINARY='/nonexistent/route-sdk-test-executable';
assert.throws(()=>djangoResolver.extract('urls.py','urlpatterns=[]'),/BROKEN_PORTABLE_ADAPTER_TRANSPORT/);
