/** Windows QA: installed browser + compiled bridge; only core DEMO, isolated profile. */
import {mkdtemp,readFile,realpath,rm,mkdir} from "node:fs/promises";
import {tmpdir} from "node:os";
import {join,dirname} from "node:path";
const browserPath = process.argv[2], bridgePath = process.argv[3];
const featuresOnly = process.argv.includes("--features-only");
if (!browserPath || !bridgePath) throw new Error("Uso: bun tools/smoke-browser.ts navegador.exe bridge.exe");
const temporaryRoot = await realpath(tmpdir());const scratch = await mkdtemp(join(temporaryRoot,"x32-browser-"));
if (dirname(await realpath(scratch)) !== temporaryRoot) throw new Error("Directorio temporal inesperado");
const profile = join(scratch,"profile");await mkdir(profile);
const reserve = Bun.serve({hostname:"127.0.0.1",port:0,fetch:()=>new Response()});const port = reserve.port;reserve.stop(true);
const origin = `http://127.0.0.1:${port}`;
const bridge = Bun.spawn([bridgePath,"--serve","--listen",`127.0.0.1:${port}`,"--origin",origin,"--pair-iem","2"],{stdout:"pipe",stderr:"pipe",windowsHide:true});
const browser = Bun.spawn([browserPath,"--headless=new","--disable-gpu","--disable-background-networking","--no-first-run","--remote-debugging-port=0",`--user-data-dir=${profile}`,"about:blank"],{stdout:"ignore",stderr:"ignore",windowsHide:true});
async function until<T>(read:()=>Promise<T|undefined>, timeout = 10000): Promise<T> {const start = Date.now();while (Date.now()-start < timeout) {const result = await read();if (result !== undefined) return result;await Bun.sleep(50);}throw new Error("Timeout de comprobación de navegador");}
let socket: WebSocket | undefined;
const pending = new Map<number,{resolve:(value:unknown)=>void;reject:(reason:Error)=>void}>();let requestId = 0;
const diagnostics:Record<string,number> = {};
function send<T>(method: string, params: Record<string,unknown> = {},sessionId?:string): Promise<T> {return new Promise((resolve,reject)=>{const id = ++requestId;const timeout = setTimeout(()=>{pending.delete(id);reject(new Error(`Timeout CDP ${method}`));},10000);pending.set(id,{resolve:value=>{clearTimeout(timeout);resolve(value as T);},reject:reason=>{clearTimeout(timeout);reject(reason);}});socket?.send(JSON.stringify({id,method,params,...(sessionId ? {sessionId} : {})}));});}
try {
  const reader = bridge.stdout.getReader();let pairing = "";
  while (!pairing.match(/IEM bus 2.*[a-f0-9]{64}/)) {const chunk = await reader.read();if (chunk.done || pairing.length>4096) throw new Error("Invitaciones incompletas");pairing += new TextDecoder().decode(chunk.value);}reader.releaseLock();
  const code = pairing.match(/[a-f0-9]{64}/)?.[0],iemCode = pairing.match(/IEM bus 2.*: ([a-f0-9]{64})/)?.[1];if (!code || !iemCode) throw new Error("El bridge no proporcionó emparejamiento temporal");
  await until(async()=>{try {return (await fetch(origin)).ok ? true : undefined;} catch {return undefined;}});
  const debugging = await until(async()=>{try {const lines = (await readFile(join(profile,"DevToolsActivePort"),"utf8")).trim().split(/\r?\n/);return lines.length >= 2 ? lines : undefined;}catch{return undefined;}});
  socket = new WebSocket(`ws://127.0.0.1:${debugging[0]}${debugging[1]}`);
  await new Promise<void>((resolve,reject)=>{socket?.addEventListener("open",()=>resolve(),{once:true});socket?.addEventListener("error",()=>reject(new Error("No se pudo abrir CDP")),{once:true});});
  socket.addEventListener("message",event=>{const message = JSON.parse(String(event.data)) as {id?:number;result?:unknown;error?:{message:string};method?:string;params?:{response?:{opcode?:number;url?:string;status?:number}}};if (!message.id) {if (message.method === "Network.webSocketFrameReceived") {const key = `ws${message.params?.response?.opcode}`;diagnostics[key] = (diagnostics[key] ?? 0)+1;}if (message.method === "Network.responseReceived" && message.params?.response?.url?.includes("/api/events")) {const key = `events${message.params.response.status}`;diagnostics[key] = (diagnostics[key] ?? 0)+1;}return;}const request = pending.get(message.id);if (request) {pending.delete(message.id);if (message.error) request.reject(new Error(message.error.message));else request.resolve(message.result);}});
  const target = await send<{targetId:string}>("Target.createTarget",{url:origin});const attached = await send<{sessionId:string}>("Target.attachToTarget",{targetId:target.targetId,flatten:true});const session = attached.sessionId;
  await send("Network.enable",{},session);
  const evaluate = async <T>(expression:string,targetSession = session):Promise<T> => {const result = await send<{result:{value:T};exceptionDetails?:unknown}>("Runtime.evaluate",{expression,returnByValue:true,awaitPromise:true},targetSession);if (result.exceptionDetails) throw new Error("Error al evaluar la aplicación");return result.result.value;};
  await until(async()=>await evaluate<boolean>("document.querySelector('[data-view=Configuración]')?.disabled === false") ? true : undefined);
  await evaluate("document.querySelector('[data-view=Configuración]').click()");
  await evaluate("[...document.querySelectorAll('button')].find(button=>button.textContent==='Mostrar QR de acceso al bridge').click()");
  await until(async()=>await evaluate<boolean>("document.querySelector('.pairing-dialog canvas')?.width>100 && document.querySelector('.pairing-dialog a')?.origin===location.origin") ? true : undefined);
  await evaluate("[...document.querySelectorAll('.pairing-dialog button')].find(button=>button.textContent==='Cerrar').click()");
  await until(async()=>await evaluate<boolean>("document.querySelector('.pairing-dialog')===null") ? true : undefined);
  await evaluate(`document.querySelector('input[type=password]').value=${JSON.stringify(code)};[...document.querySelectorAll('button')].find(button=>button.textContent==='Emparejar bridge').click()`);
  await until(async()=>await evaluate<boolean>("document.cookie === '' && document.querySelector('input[type=password]')?.value === ''") ? true : undefined);
  await evaluate("[...document.querySelectorAll('button')].find(button=>button.textContent==='Iniciar DEMO aislada').click()");
  await until(async()=>await evaluate<boolean>("document.querySelector('#topStatus')?.textContent?.includes('DEMO')") ? true : undefined);
  await evaluate("document.querySelector('[data-view=Mezclador]').click()");
  await until(async()=>await evaluate<boolean>("[...document.querySelectorAll('.desk-bank .desk-fader')].filter(input=>!input.disabled).length>=2 && document.querySelector('.master-strip .desk-fader')?.disabled === false") ? true : undefined);
  const meters = await evaluate<unknown>("({value:document.querySelector('.desk-bank meter')?.value,height:document.querySelector('.desk-bank canvas')?.getBoundingClientRect().height,label:document.querySelector('.desk-bank meter')?.getAttribute('aria-label')})");console.log(JSON.stringify({meters}));
  await until(async()=>await evaluate<boolean>("document.querySelector('.desk-bank meter')?.value > -120") ? true : undefined);
  const results: unknown[] = [];
  if (!featuresOnly) {
  for (const [width,height] of [[720,560],[1280,720],[1920,1080],[3840,2160],[360,780],[390,844]] as const) {
    await send("Emulation.setDeviceMetricsOverride",{width,height,deviceScaleFactor:1,mobile:width<500},session);
    const layout = await evaluate<{width:number;height:number;mainRight:number;mainLeft:number;horizontalOverflow:boolean;muteBottom:number;font:string}>("(()=>{const main=document.querySelector('.master-strip').getBoundingClientRect();return {width:innerWidth,height:innerHeight,mainRight:main.right,mainLeft:main.left,horizontalOverflow:document.documentElement.scrollWidth>innerWidth,muteBottom:document.querySelector('.master-strip .channel-actions').getBoundingClientRect().bottom,font:getComputedStyle(document.body).fontFamily}})()");
    if (layout.horizontalOverflow || layout.mainRight > width+1 || layout.mainLeft < 0 || layout.muteBottom > height) {const image = await send<{data:string}>("Page.captureScreenshot",{format:"png",captureBeyondViewport:false},session);await Bun.write(join(scratch,"failed.png"),Buffer.from(image.data,"base64"));console.error(JSON.stringify({layout,screenshots:scratch}));throw new Error(`Main/MUTE fuera de pantalla ${width}×${height}`);}
    results.push(layout);const screenshot = await send<{data:string}>("Page.captureScreenshot",{format:"png",captureBeyondViewport:false},session);await Bun.write(join(scratch,`${width}x${height}.png`),Buffer.from(screenshot.data,"base64"));
  }
  await send("Emulation.setDeviceMetricsOverride",{width:1280,height:720,deviceScaleFactor:1,mobile:false},session);
  await send("Emulation.setTouchEmulationEnabled",{enabled:true,maxTouchPoints:5},session);
  const rectangles = await evaluate<{x:number;y:number;height:number}[]>("[...document.querySelectorAll('.desk-bank .desk-fader')].slice(0,2).map(input=>{const box=input.getBoundingClientRect();return {x:box.x+box.width/2,y:box.y,height:box.height}})");
  const points = (fractions: number[]): {x:number;y:number;id:number}[] => rectangles.map((box,index)=>({x:box.x,y:box.y+box.height*(fractions[index] ?? 0.5),id:index+1}));
  await send("Input.dispatchTouchEvent",{type:"touchStart",touchPoints:points([0.75,0.25])},session);
  await send("Input.dispatchTouchEvent",{type:"touchMove",touchPoints:points([0.1,0.75])},session);
  await send("Input.dispatchTouchEvent",{type:"touchEnd",touchPoints:[]},session);
  await until(async()=>await evaluate<boolean>("(async()=>{const state=await (await fetch('/api/snapshot',{method:'POST',headers:{'Content-Type':'application/json','X-X32-Contract-Version':'1'},body:'{}'})).json();if(state.mode!=='demo')throw new Error('No es DEMO');const levels=[1,2].map(index=>state.controls.find(control=>control.target.kind==='channel'&&control.target.index===index&&control.parameter==='fader')?.observed);return levels[0]>-5&&levels[1]<-30})()") ? true : undefined);
  await evaluate("document.querySelector('.desk-bank .desk-fader').focus();document.querySelector('.desk-bank').scrollLeft=130");
  await Bun.sleep(200);
  const stable = await evaluate<boolean>("document.activeElement?.classList.contains('desk-fader')&&document.querySelector('.desk-bank').scrollLeft>=129");if (!stable) throw new Error("Foco o scroll reconstruidos por estado");
  await evaluate("document.querySelector('.desk-bank').scrollLeft=0");
  const tapBox = await evaluate<{x:number;y:number}>("(()=>{const box=document.querySelector('.desk-bank .desk-fader').getBoundingClientRect();return {x:box.x+box.width/2,y:box.y+box.height/2}})()");
  for (let tap = 0;tap<2;tap++) {await send("Input.dispatchTouchEvent",{type:"touchStart",touchPoints:[{...tapBox,id:1}]},session);await send("Input.dispatchTouchEvent",{type:"touchEnd",touchPoints:[]},session);}
  await until(async()=>await evaluate<boolean>("(async()=>{const state=await(await fetch('/api/snapshot',{method:'POST',headers:{'Content-Type':'application/json','X-X32-Contract-Version':'1'},body:'{}'})).json();return state.mode==='demo'&&Math.abs(state.controls.find(control=>control.target.kind==='channel'&&control.target.index===1&&control.parameter==='fader').observed)<0.001})()") ? true : undefined);
  await evaluate("document.querySelector('#themeButton').click()");const light = await send<{data:string}>("Page.captureScreenshot",{format:"png",captureBeyondViewport:false},session);await Bun.write(join(scratch,"light.png"),Buffer.from(light.data,"base64"));
  await evaluate("document.querySelector('.top-menu').click();for(const input of document.querySelectorAll('dialog[open] input[type=range]')){input.value=input.max;input.dispatchEvent(new Event('input',{bubbles:true}))}[...document.querySelectorAll('dialog[open] button')].find(button=>button.textContent==='Cerrar').click()");
  for (const [width,height,scale] of [[720,560,1.5],[720,560,2],[390,844,2],[844,390,2]] as const) {
    await send("Emulation.setDeviceMetricsOverride",{width,height,deviceScaleFactor:scale,mobile:width<500},session);
    const valid = await evaluate<boolean>("(()=>{const box=document.querySelector('.master-strip .channel-actions').getBoundingClientRect();return document.documentElement.scrollWidth<=innerWidth&&box.right<=innerWidth&&box.bottom<=innerHeight})()");
    if (!valid) {const screenshot = await send<{data:string}>("Page.captureScreenshot",{format:"png",captureBeyondViewport:false},session);await Bun.write(join(scratch,"extreme-failed.png"),Buffer.from(screenshot.data,"base64"));throw new Error(`Controles máximos/DPI emulado ${width}×${height} @${scale}; ${scratch}`);}
  }
  }
  await evaluate("[...document.querySelectorAll('button')].find(button=>button.textContent==='RTA').click()");
  await until(async()=>await evaluate<boolean>("document.querySelector('.rta-dialog')?.dataset.sequence !== undefined && document.querySelector('.rta-dialog td')?.textContent?.includes('dB')") ? true : undefined);
  await evaluate("(()=>{const source=document.querySelector('.rta-dialog select');source.value='50';source.dispatchEvent(new Event('change',{bubbles:true}))})()");
  await until(async()=>await evaluate<boolean>("(async()=>{const state=await(await fetch('/api/snapshot',{method:'POST',headers:{'Content-Type':'application/json','X-X32-Contract-Version':'1'},body:'{}'})).json();return state.mode==='demo'&&state.controls.some(control=>control.target.kind==='analyzer'&&control.parameter==='source'&&control.observed===50)})()") ? true : undefined);
  await evaluate("[...document.querySelectorAll('.rta-dialog button')].find(button=>button.textContent==='Cerrar').click()");
  await until(async()=>await evaluate<boolean>("document.querySelector('.rta-dialog')===null") ? true : undefined);
  await evaluate("document.querySelector('[data-view=Procesado]').click();[...document.querySelectorAll('button')].find(button=>button.textContent==='Leer procesado').click()");
  await until(async()=>await evaluate<boolean>("[...document.querySelectorAll('#viewContent label')].some(label=>label.textContent.includes('banda 1')&&label.textContent.includes('Hz')&&label.querySelector('input')?.disabled===false)") ? true : undefined);
  const context = await send<{browserContextId:string}>("Target.createBrowserContext");
  const iemTarget = await send<{targetId:string}>("Target.createTarget",{url:origin,browserContextId:context.browserContextId});
  const iemSession = (await send<{sessionId:string}>("Target.attachToTarget",{targetId:iemTarget.targetId,flatten:true})).sessionId;
  await until(async()=>await evaluate<boolean>("document.querySelector('[data-view=Configuración]')?.disabled===false",iemSession) ? true : undefined);
  await evaluate("document.querySelector('[data-view=Configuración]').click()",iemSession);
  await evaluate(`document.querySelector('input[type=password]').value=${JSON.stringify(iemCode)};[...document.querySelectorAll('button')].find(button=>button.textContent==='Emparejar bridge').click()`,iemSession);
  await until(async()=>await evaluate<boolean>("document.querySelector('input[type=password]')?.value===''",iemSession) ? true : undefined);
  await evaluate("document.querySelector('[data-view=Mezclador]').click()",iemSession);
  await until(async()=>await evaluate<boolean>("document.querySelector('.desk-toolbar select')?.value==='2'&&document.querySelectorAll('.desk-bank .desk-fader').length===32&&document.querySelector('.master-strip')===null",iemSession) ? true : undefined);
  await evaluate("[...document.querySelectorAll('.desk-toolbar button')].find(button=>button.textContent==='Buses').click()",iemSession);
  await until(async()=>await evaluate<boolean>("document.querySelectorAll('.desk-bank .desk-fader').length===1&&document.querySelector('.desk-bank meter')?.value>-120",iemSession) ? true : undefined);
  await send("Target.disposeBrowserContext",{browserContextId:context.browserContextId});
  console.log(JSON.stringify({result:featuresOnly ? "QR sin secretos, RTA y unidades físicas comprobados en DEMO" : "DEMO, dos punteros, foco/scroll, Main, QR, RTA y procesado comprobados",emulation:results,screenshots:scratch}));
} finally {
  console.log(JSON.stringify({diagnostics}));
  if (socket?.readyState === WebSocket.OPEN) await send("Browser.close").catch(()=>{});
  socket?.close();browser.kill();bridge.kill();
  // Only remove the fresh isolated profile, never a user's browser profile.
  if (dirname(profile) === scratch && dirname(scratch) === temporaryRoot) await rm(profile,{recursive:true,force:true}).catch(()=>{});
}
