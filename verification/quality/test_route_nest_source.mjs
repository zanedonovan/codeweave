// Real held inspect_routes SDK only; no substitute result or project scan.
import assert from 'node:assert/strict';
import {nestjsResolver} from './route_adapter.mjs';

const context=(files={})=>({
  readFile:path=>Object.hasOwn(files,path)?files[path]:null,
  getAllFiles:()=>Object.keys(files).filter(path=>path!=='package.json')
});
assert.equal(nestjsResolver.detect(context({'package.json':'{"dependencies":{"@nestjs/common":"^10.0.0"}}'})),true);
assert.equal(nestjsResolver.detect(context({'package.json':'{"dependencies":{"express":"^4"}}'})),false);
assert.equal(nestjsResolver.detect(context({'src/a.controller.ts':"@Controller('x')\nexport class C {}"})),true);
assert.equal(nestjsResolver.detect(context({'src/a.controller.ts':"// @Controller('x')\nexport class C {}"})),false);
assert.throws(()=>nestjsResolver.detect({readFile:()=>null,getAllFiles:()=>['../foreign.controller.ts']}),/UNSUPPORTED_PORTABLE_ADAPTER_OPERATION/);
assert.throws(()=>nestjsResolver.detect({readFile:()=>null,getAllFiles:()=>Array(17).fill('a.controller.ts')}),/UNSUPPORTED_PORTABLE_ADAPTER_OPERATION/);
