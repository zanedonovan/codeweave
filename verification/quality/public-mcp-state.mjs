let value=null;
export function begin(title){
    if(value!==null||typeof title!=='string'||title.length===0)throw Error('BROKEN_PUBLIC_MCP_TRANSPORT: overlapping fixture title');
    value=title;
}
export function currentTitle(){
    if(value===null)throw Error('BROKEN_PUBLIC_MCP_TRANSPORT: missing fixture title');
    return value;
}
export function end(title){
    if(value!==title)throw Error('BROKEN_PUBLIC_MCP_TRANSPORT: changed fixture title');
    value=null;
}
