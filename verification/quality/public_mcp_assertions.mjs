import fs from 'node:fs';
import {afterEach,beforeEach,expect} from 'vitest';
import {begin,end} from './public-mcp-state.mjs';
function title(ctx){const names=[];let task=ctx.task;while(task){if(task.name)names.unshift(task.name);task=task.suite}return names.join(' ')}
beforeEach(ctx=>{begin(title(ctx));expect.hasAssertions();if(process.env.PUBLIC_MCP_TRACE&&!fs.existsSync(process.env.PUBLIC_MCP_TRACE))fs.closeSync(fs.openSync(process.env.PUBLIC_MCP_TRACE,'wx',0o600))});
afterEach(ctx=>{
    const name=title(ctx);
    const record={title:name,calls:expect.getState().assertionCalls};
    fs.appendFileSync(process.env.PUBLIC_MCP_ASSERTIONS,JSON.stringify(record)+'\n');
    end(name);
});
