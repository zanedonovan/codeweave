// Adapt only method names and transport. All syntax/path classification and
// observations are returned directly from the compiled public Rust API.
import {execFileSync} from 'node:child_process';
const inspect=(framework,path,source='')=>JSON.parse(execFileSync(process.env.CODEWEAVE_ROUTE_SDK,[],{input:JSON.stringify({framework,path,source}),encoding:'utf8'}));
const extractor=framework=>({extract:(p,s)=>inspect(framework,p,s)});
export const djangoResolver=extractor('django'), flaskResolver=extractor('flask'), fastapiResolver=extractor('fastapi'), playResolver=extractor('play'),astroResolver=extractor('astro');
export const isPlayRoutesFile=p=>inspect('isPlayRoutesFile',p),isSourceFile=p=>inspect('isSourceFile',p);

export const goResolver=extractor('go'),goframeResolver={...extractor('goframe'),detect:ctx=>inspect('declaresGoFrame','go.mod',ctx.readFile('go.mod')??'')};
export const expressResolver=extractor('express'),nestjsResolver=extractor('nestjs'),reactResolver=extractor('react');
export const springResolver=extractor('spring'),rustResolver=extractor('rust'),laravelResolver=extractor('laravel'),railsResolver=extractor('rails'),aspnetResolver=extractor('aspnet');
