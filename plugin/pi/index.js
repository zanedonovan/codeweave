/** Pi extension entry point; no shell, network, startup hooks, or writes. */
export default function register(pi) {
  if (typeof pi.registerMcpServer !== "function") {
    throw new Error("Codeweave requires Pi with native registerMcpServer support.");
  }
  pi.registerMcpServer("codeweave", {
    command: "codeweave",
    args: ["serve", "--mcp"],
    description: "Explore the local indexed code graph. Check its revision and cite paths; inferred edges are not compiler proof.",
  });
}
