// Transport only. Do not normalize/parse/infer a result from the expected test value here.
import { execFileSync } from 'node:child_process';
const invoke = request => JSON.parse(execFileSync(process.env.CODEWEAVE_BODY_BINARY, [], {input:JSON.stringify(request),encoding:'utf8'}));
export const parseQuery=input=>invoke({op:'parse',input});
export const boundedEditDistance=(input,other,budget)=>invoke({op:'distance',input,other,budget});
export const normalizeQuerySpelling=input=>invoke({op:'normalize',input});
