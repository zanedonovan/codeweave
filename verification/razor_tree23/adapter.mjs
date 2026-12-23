export {default,CodeGraph} from './php-base.mjs';
export * from './php-base.mjs';
// Port lane uses the real local index/files and scope commands, not the original scanner.
import {scanDirectory as nativeScan} from './scope-base.mjs';
export function scanDirectory(project) {
  try {return nativeScan(project);} catch (err) {
    if (String(err).includes('invalid utf-8 sequence')) throw Error('NATIVE_SCAN_REFUSED: non-UTF-8 input');
    throw err;
  }
}
export {discoverEmbeddedRepoRoots,buildScopeIgnore,buildScopeIgnore as buildDefaultIgnore} from './scope-base.mjs';
