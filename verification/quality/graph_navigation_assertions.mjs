import fs from 'node:fs';
import {afterEach,beforeEach,expect} from 'vitest';
beforeEach(()=>{expect.hasAssertions()});
afterEach(ctx=>{
  const names=[];let task=ctx.task;
  while(task){if(task.name)names.unshift(task.name);task=task.suite}
  const record={title:names.join(' '),calls:expect.getState().assertionCalls};
  fs.appendFileSync(process.env.GRAPH_NAV_ASSERTIONS,JSON.stringify(record)+'\n');
});
