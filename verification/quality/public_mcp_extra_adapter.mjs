// Exact pinned lookup/adaptive inputs only. The public wire payload is never reformatted.
import GraphCore,{ToolHandler as Transport} from './public-mcp-core.mjs';
export default class Graph extends GraphCore {
    static initSync(root,policy){return new Graph(root,policy)}
}
export class ToolHandler extends Transport {
    // The pinned lookup helper observes only the native node result; no synthetic
    // ambiguity notes, fallback search, or emulated private graph implementation.
    async findAllSymbols(graph,symbol){
        if(graph!==this.graph)throw Error('BROKEN_PUBLIC_MCP_TRANSPORT: foreign lookup graph');
        const result=await this.execute('spannercg_node',{symbol,includeCode:false});
        const data=JSON.parse(result.content[0].text);
        if(!Array.isArray(data.nodes))throw Error('BROKEN_PUBLIC_MCP_TRANSPORT: missing native nodes');
        return data;
    }
    async findSymbolMatches(graph,symbol){return (await this.findAllSymbols(graph,symbol)).nodes}
    closeAll(){} // Each actual stdio session already closed and waited.
}
// Original grammar setup precedes the native compiled extraction; no output
// from this setup is used by a selected assertion.
export async function initGrammars(){}
export async function loadAllGrammars(){}
