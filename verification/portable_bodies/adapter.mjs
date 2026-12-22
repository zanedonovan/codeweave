// Port lane for unchanged, narrowly selected upstream bodies. No fixture expectations here.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createRequire } from 'node:module';
const { DatabaseSync } = createRequire(import.meta.url)('node:sqlite');

export class CodeGraph {
  static init(project) { return new CodeGraph(project); }
  static initSync(project) { return new CodeGraph(project); }
  constructor(project) {
    this.project = project;
    this.work = fs.mkdtempSync(path.join(os.tmpdir(), 'cg-port-body-'));
    this.archive = path.join(this.work, 'scope.sqlite');
  }
  cli(...args) {
    const stdout = execFileSync(process.env.CODEWEAVE_BODY_BINARY,
      ['--db', this.archive, '--repo', 'suite', ...args], { encoding: 'utf8', timeout: 45_000 });
    return JSON.parse(stdout);
  }
  indexAll() { return this.cli('index', this.project); }
  getFiles() {
    const output = this.cli('files', '--format', 'flat', '--json');
    if (output.truncated) throw new Error('incomplete file list');
    return output.files;
  }
  // Two extension-mapping bodies inspect their adapter's SQL; provide read-only views
  // on the indexed port db for their original SELECTs, not synthesized JS records.
  get db() {
    if (!this.connection) {
      this.connection = new DatabaseSync(this.archive, { readOnly: true });
      this.connection.exec(`CREATE TEMP VIEW nodes AS SELECT path AS file_path,name,kind,language
        FROM main.node WHERE repo='suite';
        CREATE TEMP VIEW files AS SELECT path,language FROM main.file WHERE repo='suite';`);
    }
    return { db: this.connection };
  }
  close() {
    this.connection?.close();
    fs.rmSync(this.work, { recursive: true, force: true });
  }
  destroy() { this.close(); }
}
export default CodeGraph;

// The port's public resting state is its index. Enumerate that, not a reconstruction
// in JS; this checks inclusion through extraction/publication (stronger than just a walk).
export function scanDirectory(project) {
  const cg = CodeGraph.initSync(project);
  try { cg.indexAll(); return cg.getFiles().map(f => f.path); } finally { cg.close(); }
}
// No JS config cache exists; every real CLI process re-reads configuration.
export function clearProjectConfigCache() {}
// These belong exclusively to tests deliberately filtered OUT of this runner.
// Throw on unexpected usage; an unavailable feature cannot silently pass.
const unused = () => { throw new Error('unselected TypeScript API invoked by native parity runner'); };
export {unused as loadIncludePatterns, unused as loadExcludePatterns, unused as loadIncludeIgnoredPatterns,
        unused as loadExtensionOverrides, unused as buildScopeIgnore, unused as detectLanguage, unused as isSourceFile};
