// The immutable original bodies launch Node with dist/bin/codegraph.js. Forward
// only their literal CLI call into the actual Rust executable and keep its exit.
const {spawnSync}=require('node:child_process');
const args=process.argv.slice(2);
if(JSON.stringify(args)!=='["status","--json"]')throw Error('unexpected status runner args');
const r=spawnSync(process.env.CODEWEAVE_BODY_BINARY,args,{stdio:'inherit'});
if(r.error)throw r.error;process.exitCode=r.status??1;
