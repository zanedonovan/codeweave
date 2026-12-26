import fs from 'node:fs';
import {afterEach,beforeEach,beforeAll,afterAll,expect} from 'vitest';
let adapter=null;
const titleOf=task=>{const names=[];while(task){if(task.name)names.unshift(task.name);task=task.suite}return names.join(' ')};
beforeAll(async()=>{
 if(process.env.WORKTREE_SESSION_LOG){
  adapter=await import('./adapter.mjs');
  adapter.beginWorktreeLog(process.env.WORKTREE_SESSION_LOG);
 }
});
beforeEach(ctx=>{expect.hasAssertions();if(adapter)adapter.worktreeCase(titleOf(ctx.task))});
afterEach(ctx=>{fs.appendFileSync(process.env.CHECKOUT_ASSERTIONS,JSON.stringify({title:titleOf(ctx.task),calls:expect.getState().assertionCalls})+'\n')});
afterAll(async()=>{if(adapter)await adapter.finishWorktreeLog()});
