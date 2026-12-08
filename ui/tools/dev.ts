import shell from "../index.html";

const server = Bun.serve({
  hostname: "127.0.0.1",
  port: 1420,
  routes: { "/": shell },
  development: true,
});
console.info(`X32 shell desconectado: ${server.url}`);
