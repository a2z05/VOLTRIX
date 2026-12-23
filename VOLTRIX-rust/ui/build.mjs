import { build } from 'esbuild';
import { mkdir, copyFile, readFile, writeFile } from 'node:fs/promises';
const web = new URL('../module/webroot/', import.meta.url);
const apk = new URL('../popup-app/app/src/main/assets/webui/', import.meta.url);
await mkdir(web,{recursive:true}); await mkdir(apk,{recursive:true});
await build({ entryPoints:['src/main.js'], bundle:true, format:'iife', platform:'browser', target:['es2020'], outfile:new URL('ksu-bridge.js',web).pathname, minify:true });
for (const name of ['index.html','style.css','app.js','ksu-bridge.js']) await copyFile(new URL(`../module/webroot/${name}`, import.meta.url), new URL(name,apk));
// The Android APK uses VoltrixNative instead of the KernelSU JS bridge. Same HTML/CSS/JS UI.
const html = await readFile(new URL('index.html',apk),'utf8');
await writeFile(new URL('index.html',apk), html.replace('<script src="ksu-bridge.js"></script>',''));
