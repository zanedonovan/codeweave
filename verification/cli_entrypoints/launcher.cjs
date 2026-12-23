// Adapt executable identity only. argv, environment, cwd, exit status, stdin and stdout remain native.
const executable = process.env.CODEWEAVE_BODY_BINARY;
process.execve(executable, [executable, ...process.argv.slice(2)], process.env);
