// Fixed local harness: use the original fixture's archive name and give its one repo an ID.
const {spawnSync}=require('node:child_process');const path=require('node:path');
const a=process.argv.slice(2);
if(!(a.length===1 && a[0]==='index' || a.length===2 && a[0]==='index' && a[1]==='--quiet'))throw Error('unexpected index arguments');
const r=spawnSync(process.env.CODEWEAVE_BODY_BINARY,a,{stdio:'inherit',env:{...process.env,SPANNERCG_REPO:'fixture',SPANNERCG_DB:path.resolve('.spannercg/spannercg.db')}});
if(r.error)throw r.error;process.exitCode=r.status??1;
