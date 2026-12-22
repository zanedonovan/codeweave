// Use Pi's actual resource loader (with the same isolated installed-package settings),
// not the fixture path as an explicit extension/skill input.
import {pathToFileURL} from 'node:url';
import path from 'node:path'; import fs from 'node:fs';
const pkg=process.argv[2];
const {DefaultResourceLoader}=await import(pathToFileURL(path.join(pkg,'dist/core/resource-loader.js')).href);
const loader=new DefaultResourceLoader({cwd:process.cwd(),agentDir:process.env.PI_CODING_AGENT_DIR,noContextFiles:true});
await loader.reload();
const loaded=loader.getExtensions();
if(loaded.errors.length) throw Error('Pi reported an extension loading error: '+JSON.stringify(loaded.errors));
const server=loaded.runtime.mcpServers.get('codeweave');
const skill=loader.getSkills().skills.filter(s=>s.name==='local-fixture-skill');
if(skill.length>1)throw Error('multiple local skills');
console.log(JSON.stringify({server:server?.config??null,skill:skill.length?
  {filePath:skill[0].filePath,description:skill[0].description,body:fs.readFileSync(skill[0].filePath,'utf8')}:null}));
