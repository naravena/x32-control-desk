import type {Control, CoreWrite, Target} from "./types/contract";
import {LatestWriter} from "./gestures";
export {key} from "./identity";
export interface StripView { element: HTMLElement; update(controls: Control[], connected: boolean): void; meter(dbfs: number|null,label:string): void; reduction(kind:"gate"|"comp",db:number|null,label:string): void; cancel(): void }
function node<K extends keyof HTMLElementTagNameMap>(tag: K, className: string, text?: string): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag); element.className = className; if (text) element.textContent = text; return element;
}
export function strip(target: Target, write: (command: Omit<CoreWrite, "sessionId">) => Promise<void>, failed: (error: unknown) => void): StripView {
  const element = node("article", "channel-tile desk-strip");
  const labels: Record<string,string> = {channel:"Canal",aux:"Aux",fxReturn:"Retorno FX",bus:"Bus",dca:"DCA",matrix:"Matriz",muteGroup:"Mute group"};
  const label = target.kind === "send" ? `Canal ${target.index} → Bus ${target.bus}` : "index" in target ? `${labels[target.kind] ?? target.kind} ${target.index}` : target.kind === "main" ? "MAIN LR" : "MONO";
  const name = node("b", "scribble", label); const value = node("output", "db", "—");
  const meter = node("meter", "accessible-meter"); meter.min = -120; meter.max = 10; meter.value = -120; meter.setAttribute("aria-label", `Medidor ${label}, no disponible`);
  const canvas = node("canvas", "meter-canvas"); canvas.width = 100; canvas.height = 12; canvas.setAttribute("aria-hidden","true");
  const grCanvas = node("canvas","gr-canvas");grCanvas.width = 100;grCanvas.height = 6;grCanvas.setAttribute("aria-hidden","true");
  const grText = node("span","gr-copy","GR: —");grText.title = "P: puerta; C: compresión; dB de reducción";
  const gateMeter = node("meter","accessible-meter"), compMeter = node("meter","accessible-meter");for (const meter of [gateMeter,compMeter]) {meter.min = 0;meter.max = 120;meter.value = 0;meter.setAttribute("aria-label",`Reducción ${label}, desconocida`);}
  let gate: number | null = null, comp: number | null = null;
  const rename = node("input","strip-name"); rename.type = "text";rename.maxLength = 12;rename.setAttribute("aria-label",`Nombre ${label}`);rename.disabled = true;
  const color = node("input","strip-color");color.type = "number";color.min = "0";color.max = "15";color.step = "1";color.setAttribute("aria-label",`Color ${label} (0–15)`);color.disabled = true;
  const pan = node("input","strip-pan");pan.type = "range";pan.min = "0";pan.max = "1";pan.step = "0.01";pan.setAttribute("aria-label",`Panorama ${label} (0 izquierda, 0,5 centro, 1 derecha)`);pan.disabled = true;
  const identity = node("details","strip-identity");identity.append(node("summary","","Identidad"),rename,color);
  rename.addEventListener("change",()=>{if (!rename.disabled) void write({target,parameter:"name",value:rename.value}).catch(failed);});
  color.addEventListener("change",()=>{if (!color.disabled && color.validity.valid) void write({target,parameter:"color",value:Number(color.value)}).catch(failed);});
  pan.addEventListener("change",()=>{if (!pan.disabled) void write({target,parameter:"pan",value:Number(pan.value)}).catch(failed);});
  pan.addEventListener("dblclick",()=>{if (!pan.disabled) {pan.value = "0.5";void write({target,parameter:"pan",value:0.5}).catch(failed);}});
  const fader = node("input", "desk-fader"); fader.type = "range"; fader.min = "-90"; fader.max = "10"; fader.step = "0.1"; fader.value = "-90"; fader.disabled = true; fader.setAttribute("aria-label", `Nivel ${label} en dB`);
  const actions = node("div", "channel-actions"); const mute = node("button", "mute-button", "MUTE"); const solo = node("button", "solo-button", "SOLO");
  mute.disabled = true; solo.disabled = true; actions.append(mute, solo); element.append(name, identity, canvas, meter, grCanvas,grText,gateMeter,compMeter,value, pan, fader, actions);
  let accepting = false; let active: number | null = null; let controls: Control[] = []; let writer = new LatestWriter<number>(v => write({target, parameter: "fader", value: v}), failed);
  let touchStart:{x:number;y:number;at:number}|null = null,lastTap:{x:number;y:number;at:number}|null = null;
  const send = (): void => {if (!accepting || fader.disabled) return; value.textContent = `${Number(fader.value).toFixed(1)} dB`; writer.move(Number(fader.value)); };
  fader.addEventListener("pointerdown", event => {if (active !== null && active !== event.pointerId) {event.preventDefault();return;}if (!fader.disabled) {accepting = true; active = event.pointerId;touchStart = event.pointerType === "touch" ? {x:event.clientX,y:event.clientY,at:event.timeStamp} : null; fader.setPointerCapture(event.pointerId);}});
  fader.addEventListener("keydown", () => {if (!fader.disabled) accepting = true;});
  fader.addEventListener("input", send);
  fader.addEventListener("pointermove",event=>{if (active === event.pointerId && touchStart && Math.hypot(event.clientX-touchStart.x,event.clientY-touchStart.y)>=8) touchStart = null;});
  fader.addEventListener("change", () => {if (accepting && !fader.disabled) writer.finish(Number(fader.value));});
  fader.addEventListener("pointerup", event => {if (active === event.pointerId) {active = null; if (accepting && !fader.disabled) {const tap = touchStart && event.timeStamp-touchStart.at<250 && Math.hypot(event.clientX-touchStart.x,event.clientY-touchStart.y)<8;if (tap && lastTap && event.timeStamp-lastTap.at<350 && Math.hypot(event.clientX-lastTap.x,event.clientY-lastTap.y)<20) {fader.value = "0";value.textContent = "0.0 dB";lastTap = null;}else lastTap = tap ? {x:event.clientX,y:event.clientY,at:event.timeStamp} : null;writer.finish(Number(fader.value));}touchStart = null;accepting = false;}});
  const cancel = (): void => {accepting = false;touchStart = null;lastTap = null; if (active !== null && fader.hasPointerCapture(active)) fader.releasePointerCapture(active); active = null; writer.cancel(); writer = new LatestWriter(v => write({target, parameter: "fader", value: v}), failed);};
  fader.addEventListener("pointercancel", cancel);
  fader.addEventListener("lostpointercapture", () => {if (active !== null) cancel();});
  fader.addEventListener("wheel", event => {if (fader.disabled) return;event.preventDefault();accepting = true;fader.value = String(Number(fader.value) + (event.deltaY < 0 ? 1 : -1) * (event.shiftKey ? 0.1 : event.ctrlKey ? 3 : 1));send();accepting = false;}, {passive:false});
  fader.addEventListener("dblclick", () => {if (!fader.disabled) {fader.value = "0"; value.textContent = "0.0 dB"; writer.finish(0);}});
  for (const [button, parameter] of [[mute,"mute"],[solo,"solo"]] as const) button.addEventListener("click", () => {const control = controls.find(c => c.parameter === parameter); if (typeof control?.observed === "boolean") void write({target, parameter, value: !control.observed}).catch(failed);});
  return {element, cancel, meter(dbfs,description) {meter.value = dbfs ?? -120;meter.setAttribute("aria-valuetext",dbfs === null ? "Desconocido" : `${dbfs.toFixed(1)} dBFS`);meter.setAttribute("aria-label",`${description} ${label}: ${dbfs === null ? "desconocido" : `${dbfs.toFixed(1)} dBFS`}`);canvas.title = description; const context = canvas.getContext("2d"); if (context) {context.clearRect(0,0,100,12);if (dbfs === null) return;context.fillStyle = getComputedStyle(element).getPropertyValue(dbfs >= 0 ? "--colorStatusDangerForeground1" : "--colorStatusSuccessForeground1").trim();context.fillRect(0,0,Math.max(0,Math.min(100,(dbfs+120)/130*100)),12);}}, reduction(kind,db,description) {if (kind === "gate") gate = db;else comp = db;const meter = kind === "gate" ? gateMeter : compMeter;meter.value = db ?? 0;meter.setAttribute("aria-valuetext",db === null ? "Desconocido" : `${db.toFixed(1)} dB`);meter.setAttribute("aria-label",`${description} ${label}: ${db === null ? "desconocido" : `${db.toFixed(1)} dB`}`);grText.textContent = `P:${gate?.toFixed(1) ?? "—"} C:${comp?.toFixed(1) ?? "—"} dB`;const context = grCanvas.getContext("2d");if (context) {context.clearRect(0,0,100,6);for (const [value,y,token] of [[gate,0,"--colorBrandForeground1"],[comp,3,"--colorStatusWarningForeground1"]] as const) if (value !== null) {context.fillStyle = getComputedStyle(element).getPropertyValue(token).trim();context.fillRect(0,y,Math.min(100,Math.max(0,value/120*100)),3);}}}, update(next, connected) {
    controls = next;
    for (const [input,parameter] of [[rename,"name"],[color,"color"],[pan,"pan"]] as const) {const current = controls.find(c=>c.parameter === parameter);input.hidden = current === undefined;input.disabled = !connected || current?.observed === null;if (current && document.activeElement !== input) input.value = String(current.observed ?? "");}
    identity.hidden = rename.hidden && color.hidden;
    const observed = controls.find(c => c.parameter === "fader");
    fader.disabled = !connected || typeof observed?.observed !== "number";
    if (fader.disabled && active === null) value.textContent = "—";
    if (active === null && typeof observed?.observed === "number") {fader.value = String(observed.observed); value.textContent = `${observed.observed.toFixed(1)} dB${observed.pending !== null ? " · pendiente" : observed.outcome === "Unknown" ? " · resultado desconocido" : ""}`;}
    const title = controls.find(c => c.parameter === "name")?.observed; name.textContent = target.kind === "main" ? "MAIN LR" : typeof title === "string" && title ? title : label;
    for (const [button, parameter] of [[mute,"mute"],[solo,"solo"]] as const) {const current = controls.find(c => c.parameter === parameter); button.disabled = !connected || typeof current?.observed !== "boolean"; button.setAttribute("aria-pressed", String(current?.observed === true));}
    if (!connected) {cancel();canvas.getContext("2d")?.clearRect(0,0,100,12);grCanvas.getContext("2d")?.clearRect(0,0,100,6);gate = null;comp = null;grText.textContent = "GR: —";meter.value = -120;meter.setAttribute("aria-label",`Medidor ${label}, desconocido`);value.textContent = "—";}
  }};
}
