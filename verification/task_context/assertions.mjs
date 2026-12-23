import fs from 'node:fs';
import {afterEach,beforeEach,expect} from 'vitest';
beforeEach(()=>{expect.hasAssertions()});
afterEach(ctx=>{const task=ctx.task; let t=task;const names=[];
  while(t){if(t.name)names.unshift(t.name);t=t.suite}
  const record={title:names.join(' '),calls:expect.getState().assertionCalls};
  fs.appendFileSync(process.env.CONTEXT_ASSERTIONS,JSON.stringify(record)+'\n');
});
