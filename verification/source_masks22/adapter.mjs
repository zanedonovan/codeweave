export * from './member-source.mjs';
import {spawn} from 'node:child_process';
import fs from 'node:fs';
import {afterAll} from 'vitest';
// Node does not expose a public synchronous duplex-process API. This Linux QA
// transport uses blocking pipe descriptors; absence is a broken transport, not
// a missing feature or a passing test.
let child,rd,wr,closed;
function open(){
 if(child)return;
 child=spawn(process.env.CG_MASK_PROBE,[],{stdio:['pipe','pipe','inherit']});
 closed=new Promise((yes,no)=>{child.once('error',no);child.once('close',(code,signal)=>code===0?yes():no(Error('mask worker failed: '+[code,signal])));});
 const a=child.stdin?._handle,b=child.stdout?._handle;
 if(!a?.setBlocking||!b?.setBlocking)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: blocking pipes');
 child.stdout.pause();a.setBlocking(true);b.setBlocking(true);rd=b.fd;wr=a.fd;
}
function exact(size){
 const b=Buffer.alloc(size);let i=0;
 while(i<size){const n=fs.readSync(rd,b,i,size-i,null);if(!n)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: mask EOF');i+=n;}
 return b;
}
export function stripCommentsForRegex(source,language){
 open();const key=Buffer.from(language),s=Buffer.from(source),h=Buffer.alloc(5);h[0]=key.length;h.writeUInt32BE(s.length,1);
 const buf=Buffer.concat([h,key,s]);for(let i=0;i<buf.length;){const n=fs.writeSync(wr,buf,i,buf.length-i);if(!n)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: mask write');i+=n;}
 const head=exact(5),len=head.readUInt32BE(1);if(len>4<<20||head[0]>1)throw Error('BROKEN_PORTABLE_ADAPTER_TRANSPORT: mask frame');
 const body=exact(len);if(head[0])throw Error('NativeProjectionUnavailable: '+language);
 return body.toString('utf8');
}
afterAll(async()=>{if(child){child.stdin.end();await closed;}});
