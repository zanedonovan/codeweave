// Replace the test child with the real executable. No intermediary translates, injects or reorders frames.
const path=require('node:path'), exe=process.env.CODEWEAVE_BODY_BINARY;
if(JSON.stringify(process.argv.slice(2))!==JSON.stringify(['serve','--mcp']))throw Error('unexpected reference command');
process.execve(exe,[exe,'--db',path.resolve('.fixture-codeweave.sqlite'),'serve','--mcp'],process.env);
