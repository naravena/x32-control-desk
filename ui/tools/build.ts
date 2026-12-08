export {};
const result = await Bun.build({entrypoints:["./index.html"],outdir:"./dist",target:"browser",minify:true,loader:{".webmanifest":"file"}});
if (!result.success) throw new AggregateError(result.logs,"Error al compilar UI");
for (const name of ["manifest.webmanifest","icon.svg"]) await Bun.write(`dist/${name}`,Bun.file(`public/${name}`));
