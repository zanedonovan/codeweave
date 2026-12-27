// Public archived MCP transport. No formatter, private upstream API or live source read.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {createHash} from 'node:crypto';
import {spawn,spawnSync} from 'node:child_process';
import {createInterface} from 'node:readline';
import {createRequire} from 'node:module';
// Vitest's SSR resolver strips the node: prefix for this builtin. Require the
// actual pinned Node builtin explicitly, without an npm or mock fallback.
const {DatabaseSync}=createRequire(import.meta.url)('node:sqlite');
import {currentTitle} from './public-mcp-state.mjs';
const REPO='controlled',LIMIT=8*1024*1024,TRACE_LIMIT=32*1024*1024;
const hash=b=>createHash('sha256').update(b).digest('hex');
const need=(ok,msg)=>{if(!ok)throw Error('BROKEN_PUBLIC_MCP_TRANSPORT: '+msg)};
const binary=process.env.CODEWEAVE_BODY_BINARY;
function local(p,base){
    const rel=path.relative(base,p);
    return path.isAbsolute(p)&&rel!==''&&!path.isAbsolute(rel)&&rel!=='..'&&!rel.startsWith('../')&&fs.realpathSync(p)===p;
}
function inventory(root){
    need(local(root,fs.realpathSync(os.tmpdir())),'foreign fixture root');
    const files={},dirs=[root];let total=0,visited=0;
    while(dirs.length){
        const d=dirs.pop();
        for(const e of fs.readdirSync(d,{withFileTypes:true})){
            need(++visited<=512,'fixture inventory cap');
            const p=path.join(d,e.name);
            if(e.isDirectory()){need(local(p,root),'foreign directory');dirs.push(p);continue}
            need(e.isFile()&&local(p,root),'unsupported fixture entry');
            const stat=fs.lstatSync(p);need(stat.nlink===1&&stat.size<=1024*1024,'unsafe fixture leaf');
            const b=fs.readFileSync(p);total+=b.length;
            need(total<=4*1024*1024&&Object.keys(files).length<128&&b.length===stat.size,'fixture source cap');
            files[path.relative(root,p)]=hash(b);
        }
    }
    return Object.fromEntries(Object.entries(files).sort(([a],[b])=>a.localeCompare(b)));
}
const equal=(a,b)=>JSON.stringify(a)===JSON.stringify(b);
function cli(args){
    need(binary&&fs.realpathSync(binary)===binary,'missing held CLI');
    const run=spawnSync(binary,args,{encoding:'utf8',timeout:45000,maxBuffer:LIMIT});
    need(!run.error&&!run.signal&&run.status===0,'archive CLI failed');
    let value;try{value=JSON.parse(run.stdout)}catch{need(false,'invalid CLI JSON')}
    return {argv:args,stdout:run.stdout,stderr:run.stderr,rc:run.status,value};
}
function writeTrace(row){
    const dest=process.env.PUBLIC_MCP_TRACE;
    need(dest&&path.isAbsolute(dest)&&path.dirname(dest)===path.dirname(fs.realpathSync(os.tmpdir())),'foreign trace path');
    const line=JSON.stringify(row)+'\n';
    let size=0;if(fs.existsSync(dest)){
        const st=fs.lstatSync(dest);need(st.isFile()&&st.nlink===1&&!st.isSymbolicLink(),'unsafe trace');size=st.size;
    }
    need(size+Buffer.byteLength(line)<=TRACE_LIMIT,'trace byte cap');
    fs.appendFileSync(dest,line,{flag:'a',mode:0o600});
}
function heldDb(graph){
    const db=new DatabaseSync(graph.db,{readOnly:true});
    try{
        const repo=db.prepare('SELECT revision FROM repo WHERE id=?').all(REPO);
        const rows=db.prepare('SELECT path,data,source FROM file WHERE repo=? ORDER BY path').all(REPO);
        const hashes={};
        for(const row of rows){
            const data=JSON.parse(row.data);
            need(data.path===row.path&&typeof data.contentHash==='string'&&!Object.hasOwn(hashes,row.path)&&row.source===null&&data.source==null,'wrong published file');
            hashes[row.path]=data.contentHash;
        }
        return {repo,files:Object.fromEntries(Object.entries(hashes).sort(([a],[b])=>a.localeCompare(b)))};
    }finally{db.close()}
}
export default class Graph{
    static initSync(root){return new Graph(root)} // Original pinned initSync accepts only root.
    constructor(root,policy){
        if(policy!==undefined){
            need(Object.getPrototypeOf(policy)===Object.prototype&&Object.keys(policy).join(',')==='config'&&
                policy.config&&Object.getPrototypeOf(policy.config)===Object.prototype&&Object.keys(policy.config).join(',')==='include,exclude'&&
                ['**/*.rs','src/**/*.ts','**/*.ts'].some(x=>equal(policy.config.include,[x]))&&equal(policy.config.exclude,[]),'unsupported fixture policy');
            this.policy=policy.config;
        }
        this.root=root;need(local(root,fs.realpathSync(os.tmpdir())),'wrong fixture');
        this.tmp=fs.mkdtempSync(path.join(os.tmpdir(),'public-mcp-db-'));
        this.db=path.join(this.tmp,'index.sqlite');this.args=['--db',this.db,'--repo',REPO];
        if(this.policy)fs.writeFileSync(path.join(root,'spannercg.json'),JSON.stringify(this.policy),{flag:'wx'});
    }
    async indexAll(){
        this.files=inventory(this.root);
        this.publish=cli([...this.args,'--json','index',this.root]);
        this.revision=this.publish.value.revision;
        need(this.publish.value.repo===REPO&&this.publish.value.published===true&&typeof this.revision==='string'&&this.revision.length>0,'unpublished index');
        this.initial=heldDb(this);
        this.admitted=this.policy?Object.fromEntries(Object.entries(this.files).filter(([f])=>this.policy.include[0]==='**/*.rs'?f.endsWith('.rs'):f.endsWith('.ts')&&(!this.policy.include[0].startsWith('src/')||f.startsWith('src/')))):this.files;
        need(equal(this.initial.files,this.admitted)&&this.initial.repo.length===1&&this.initial.repo[0].revision===this.revision,'source/publication mismatch');
    }
    close(){this.destroy()}
    destroy(){need(local(this.tmp,fs.realpathSync(os.tmpdir())),'foreign DB cleanup');fs.rmSync(this.tmp,{recursive:true,force:true})}
}
function validArgs(name,args,policy){
    need(args&&Object.getPrototypeOf(args)===Object.prototype,'invalid arguments');
    const keys=Object.keys(args);
    const str=x=>typeof x==='string'&&x.length>0&&Buffer.byteLength(x)<=4096&&!x.includes('\0');
    if(name==='spannercg_explore'){need(str(args.query)&&(keys.length===1||policy&&keys.length===2&&keys.includes('maxFiles')&&[12,15].includes(args.maxFiles)),'unsupported explore argument');return}
    need(name==='spannercg_node'&&keys.every(k=>['file','symbol','offset','limit','symbolsOnly','includeCode'].includes(k))&&(str(args.file)||str(args.symbol)),'unsupported node argument');
    for(const k of ['file','symbol'])if(k in args)need(str(args[k]),'invalid node argument');
    for(const k of ['symbolsOnly','includeCode'])if(k in args)need(typeof args[k]==='boolean','invalid node flag');
    for(const k of ['offset','limit'])if(k in args)need(Number.isSafeInteger(args[k])&&args[k]>0&&args[k]<=10000,'invalid node bound');
}
// ESM exports imported only by unselected original private utility tests.
// A selected-body or hook reach is an explicit transport refusal, never a result.
function denyPrivate(){throw Error('BROKEN_PUBLIC_MCP_TRANSPORT: unselected private source API')}
export const scanDynamicDispatch=denyPrivate,getExploreOutputBudget=denyPrivate,getExploreBudget=denyPrivate,normalizeQuerySpelling=denyPrivate;
export class ToolHandler{
    constructor(graph){need(graph instanceof Graph,'foreign graph');this.graph=graph}
    async execute(name,args){
        const g=this.graph;validArgs(name,args,g.policy);
        need(g.initial&&equal(inventory(g.root),g.files)&&equal(heldDb(g),g.initial),'changed source/publication');
        const all=name==='spannercg_node'||g.policy&&name==='spannercg_explore';
        const argv=[...g.args,'serve','--mcp',...(all?['--tools','all']:[])];
        const adaptive=process.env.SPANNERCG_ADAPTIVE_EXPLORE;
        need(adaptive===undefined||g.policy&&name==='spannercg_explore'&&adaptive==='0','unexpected adaptive env');
        const lineNumbers=process.env.SPANNERCG_EXPLORE_LINENUMS;
        need(lineNumbers===undefined||lineNumbers==='0','unexpected line-number env');
        const p=spawn(binary,argv,{stdio:['pipe','pipe','pipe'],env:{...process.env}});
        let stdoutBytes=0,stderrBytes=0,over=false,timed=false;
        const stderr=[];
        const stop=()=>{if(!p.killed)p.kill('SIGKILL')};
        p.stdout.on('data',b=>{stdoutBytes+=b.length;if(stdoutBytes>LIMIT){over=true;stop()}});
        p.stderr.on('data',b=>{stderrBytes+=b.length;if(stderrBytes>LIMIT){over=true;stop()}else stderr.push(b)});
        const closed=new Promise(resolve=>{
            p.once('error',e=>resolve({error:String(e)}));
            p.once('close',(code,signal)=>resolve({code,signal}));
        });
        let inputError=false;p.stdin.on('error',()=>{inputError=true;stop()});
        const lines=createInterface({input:p.stdout,crlfDelay:Infinity});
        const it=lines[Symbol.asyncIterator](),sent=[],received=[];
        const time=setTimeout(()=>{timed=true;stop()},12000);
        const send=(o)=>{const v={jsonrpc:'2.0',...o};sent.push(v);p.stdin.write(JSON.stringify(v)+'\n')};
        async function read(id){
            const r=await it.next();need(!r.done,'unexpected MCP EOF');
            const value=JSON.parse(r.value);received.push(r.value);
            need(value.jsonrpc==='2.0'&&value.id===id&&!value.error&&value.result,'unexpected MCP response');
            return value.result;
        }
        let result,error;
        try{
            send({id:1,method:'initialize',params:{protocolVersion:'2025-11-25',capabilities:{},clientInfo:{name:'public-navigation-replay',version:'1'}}});
            const init=await read(1);need(init.protocolVersion==='2025-11-25','invalid protocol negotiation');
            send({method:'notifications/initialized'});
            send({id:2,method:'tools/list',params:{}});
            const listed=await read(2);
            need(Array.isArray(listed.tools)&&new Set(listed.tools.map(t=>t.name)).size===listed.tools.length&&listed.tools.some(t=>t.name===name),'missing/duplicate public tool');
            if(!all)need(listed.tools.length===1,'unexpected default catalog');
            send({id:3,method:'tools/call',params:{name,arguments:args}});
            result=await read(3);
            need(result.isError!==true&&Array.isArray(result.content)&&result.content.length===1&&result.content[0].type==='text'&&typeof result.content[0].text==='string','non-data MCP response');
            const data=JSON.parse(result.content[0].text);
            need(data.repo===REPO&&data.revision===g.revision&&Object.keys(data).length>2,'foreign/empty response');
        }catch(e){error=e}
        finally{
            p.stdin.end();const exit=await closed;clearTimeout(time);lines.close();
            need(!timed&&!over&&!inputError&&!exit.error&&exit.code===0&&exit.signal===null,'unclean MCP stdio lifecycle');
        }
        if(error)throw error;
        need(process.env.SPANNERCG_ADAPTIVE_EXPLORE===adaptive,'adaptive env changed during session');
        need(process.env.SPANNERCG_EXPLORE_LINENUMS===lineNumbers,'line-number env changed during session');
        need(equal(inventory(g.root),g.files)&&equal(heldDb(g),g.initial),'response publication drift');
        writeTrace({title:currentTitle(),sourceRoot:g.root,db:g.db,source:g.admitted,publication:g.publish,...(g.policy?{fixturePolicy:g.policy,fixtureSource:g.files}:{}),...(adaptive===undefined?{}:{adaptive}),
            pid:p.pid,executable:binary,revision:g.revision,persistedBefore:g.initial,persistedAfter:heldDb(g),archiveArgs:argv,sent,received,stderr:Buffer.concat(stderr).toString('utf8'),stdoutBytes,stderrBytes,rc:0,
            response_sha256:hash(result.content[0].text),...(lineNumbers===undefined?{}:{lineNumbers})});
        return result;
    }
}
