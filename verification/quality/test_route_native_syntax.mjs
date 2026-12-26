// Real held inspect_routes subject is mandatory; no mock result or skip.
import assert from 'node:assert/strict';
import {fabricViewResolver,expoModulesResolver,boundedSyntheticId,expressResolver} from './route_adapter.mjs';

const fabric=fabricViewResolver.extract('src/MyViewNativeComponent.ts',[
    "import { codegenNativeComponent } from 'react-native';",
    "import type { ViewProps, ColorValue } from 'react-native';",
    "export interface NativeProps extends ViewProps { color?: ColorValue; caption?: string; }",
    "export default codegenNativeComponent<NativeProps>('MyView', {});"
].join('\n'));
assert.equal(fabric.nodes.filter(n=>n.kind==='component'&&n.name==='MyView').length,1);
assert.deepEqual(fabric.nodes.filter(n=>n.kind==='property').map(n=>n.name).sort(),['caption','color']);
assert.ok(fabric.nodes.every(n=>n.metadata.scope==='syntaxCandidate'&&n.metadata.registrationVerified===false));
assert.deepEqual(fabric.references,[]);
assert.deepEqual(fabricViewResolver.extract('plain.ts','export const x = 1;').nodes,[]);

const expo=expoModulesResolver.extract('ios/HapticsModule.swift',[
    'import ExpoModulesCore',
    'public class HapticsModule: Module {',
    '  public func definition() -> ModuleDefinition {',
    '    Name("ExpoHaptics")',
    '    Function("synchronousThing") { return 1 }',
    '    Property("isAvailable") { return true }',
    '  }',
    '}'
].join('\n'));
assert.equal(expo.nodes.find(n=>n.name==='synchronousThing')?.kind,'method');
// The Rust source declaration genuinely distinguishes a property from a method.
assert.equal(expo.nodes.find(n=>n.name==='isAvailable')?.kind,'property');
assert.ok(expo.nodes.every(n=>n.qualifiedName===('ios/HapticsModule.swift::ExpoHaptics.'+n.name)&&n.metadata.scope==='syntaxCandidate'&&n.metadata.registrationVerified===false));
assert.deepEqual(expo.references,[]);
assert.deepEqual(expoModulesResolver.extract('Helper.swift','class Helper { func doX() { } }').nodes,[]);
assert.throws(()=>expoModulesResolver.extract('../foreign.swift',''),/BROKEN_PORTABLE_ADAPTER_TRANSPORT/);

const id=boundedSyntheticId('route','src/api.js',17,'GET','/users/:id');
assert.match(id,/^route:[0-9a-f]{32}$/);
assert.equal(id,boundedSyntheticId('route','src/api.js',17,'GET','/users/:id'));
assert.notEqual(id,boundedSyntheticId('route','src/other.js',17,'GET','/users/:id'));
assert.notEqual(id,boundedSyntheticId('route','src/api.js',18,'GET','/users/:id'));
assert.notEqual(id,boundedSyntheticId('route','src/api.js',17,'POST','/users/:id'));
assert.notEqual(id,boundedSyntheticId('route','src/api.js',17,'GET','/different'));
assert.ok(boundedSyntheticId('route','src/gen.js',1,'GET','x'.repeat(50000)).length<64);

const large='/api/'+'segment/'.repeat(1200);
const route=expressResolver.extract('src/generated-routes.js',
    "const app = require('express')();\napp.get('"+large+"', (req, res) => res.send('ok'));\n");
const nodes=route.nodes.filter(n=>n.id.startsWith('route:'));
assert.ok(nodes.length>0);
assert.ok(nodes.every(n=>n.id.length<100));
// This source-only SDK returns references, not published edge evidence.
assert.ok(Array.isArray(route.references));
