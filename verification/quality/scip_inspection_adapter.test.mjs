// Run only with independently held actual candidate CLI and scip_inspect.
// No mock child output, upstream code, fixture result substitution or skip.
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import {createHash} from 'node:crypto';
import {parseSymbolName,parseScipSymbol,symbolHash,loadScipDocuments,
        initGrammars,loadAllGrammars,CodeGraph,applyScipOverlay,validateScipInputs}
  from './scip_inspection_adapter.mjs';

test('closed adapter, actual public source diagnostic and digest',()=>{
  assert.throws(()=>CodeGraph.init(),/unselected SCIP API/);
  assert.throws(()=>applyScipOverlay(),/unselected SCIP API/);
  assert.throws(()=>validateScipInputs([]),/unselected SCIP API/);
  assert.throws(()=>loadScipDocuments('relative.scip'),/invalid SCIP subject\/input/);
  assert.throws(()=>loadAllGrammars(),/invalid SCIP subject\/input/);
  assert.deepEqual(parseSymbolName('pkg/`weird name`().'),{name:'weird name',shape:'method'});
  const header=parseScipSymbol('scip-typescript npm test 1.0.0 `a.ts`/greet().');
  assert.equal(header.packageNorm,'scip-typescript npm test');
  const second=parseScipSymbol('scip-typescript npm test 2.0.0 `a.ts`/greet().');
  assert.equal(header.symbolNorm,second.symbolNorm);
  assert.ok(symbolHash(header.symbolNorm).equals(symbolHash(second.symbolNorm)));
  assert.equal(symbolHash(header.symbolNorm).length,32);
  assert.deepEqual(symbolHash(header.symbolNorm),createHash('sha256').update(header.symbolNorm).digest());
  initGrammars();
  loadAllGrammars();
});

test('native SDK subjects are not substitutable',()=>{
  const old=process.env.CODEWEAVE_SCIP_PROBE;
  try {
    process.env.CODEWEAVE_SCIP_PROBE=process.env.CODEWEAVE_BODY_BINARY;
    assert.throws(()=>parseSymbolName('pkg/A#'),/invalid SCIP subject\/input/);
  } finally {if(old===undefined)delete process.env.CODEWEAVE_SCIP_PROBE;else process.env.CODEWEAVE_SCIP_PROBE=old;}
});

test('real explicit wire input boundary refuses symlink and duplicate operands',()=>{
  const root=fs.mkdtempSync(path.join(fs.realpathSync(os.tmpdir()),'scip-boundary-test-'));
  try {
    const file=path.join(root,'one.scip'),alias=path.join(root,'alias.scip');
    fs.writeFileSync(file,Buffer.from([10,0]),{flag:'wx'});
    fs.symlinkSync(file,alias);
    assert.throws(()=>loadScipDocuments(alias),/invalid SCIP subject\/input/);
    assert.throws(()=>loadScipDocuments([file,file]),/invalid SCIP subject\/input/);
  } finally {fs.rmSync(root,{recursive:true,force:true});}
});
