import type {CoreSnapshot,DeskTransport} from "./types/contract";
import {decodeMeter} from "./meters";

/** A visible, explicitly opened analyzer owns a short core lease, never a mixer session. */
export function openRta(transport:DeskTransport,current:()=>CoreSnapshot|null,failed:(error:unknown)=>void):void {
  const initial = current();if (!initial?.connected || !initial.rtaSources?.length) return;
  const sessionId = initial.sessionId;
  const dialog = document.createElement("dialog");dialog.className = "confirm-dialog rta-dialog";
  const title = document.createElement("h2");title.textContent = "Analizador RTA";
  const note = document.createElement("p");note.textContent = "100 bandas recibidas de core · dB. Frecuencias centrales no acreditadas. DEMO usa datos sintéticos.";
  const source = document.createElement("select");source.setAttribute("aria-label","Fuente observada de RTA");
  for (const item of initial.rtaSources) {const option = document.createElement("option");option.value = String(item.id);option.textContent = item.label;source.append(option);}
  const observed = initial.controls.find(item=>item.target.kind === "analyzer" && item.parameter === "source")?.observed;
  source.value = typeof observed === "number" ? String(observed) : "";source.disabled = typeof observed !== "number" || initial.writeSupported === false;
  source.addEventListener("change",()=>{const state = current();if (state?.sessionId !== sessionId || !state.connected || document.hidden) return;void transport.write({sessionId,target:{kind:"analyzer"},parameter:"source",value:Number(source.value)}).catch(failed);});
  const canvas = document.createElement("canvas");canvas.width = 800;canvas.height = 240;canvas.setAttribute("aria-hidden","true");
  const status = document.createElement("p");status.setAttribute("role","status");status.textContent = "Esperando datos";
  const details = document.createElement("details");const summary = document.createElement("summary");summary.textContent = "Valores accesibles por banda";details.append(summary);
  const table = document.createElement("table");const caption = document.createElement("caption");caption.textContent = "RTA: índice de banda y nivel en dB";table.append(caption);
  const values:HTMLTableCellElement[] = [];
  for (let index = 0;index < 100;index++) {const row = table.insertRow();const label = document.createElement("th");label.scope = "row";label.textContent = String(index+1);const value = row.insertCell();value.textContent = "Desconocido";row.prepend(label);values.push(value);}details.append(table);
  const resume = document.createElement("button");resume.className = "button";resume.textContent = "Reanudar lectura";resume.hidden = true;
  const close = document.createElement("button");close.className = "button";close.textContent = "Cerrar";
  dialog.append(title,note,source,canvas,status,resume,details,close);document.body.append(dialog);dialog.showModal();
  let closed = false,active = true,timer:ReturnType<typeof setTimeout>|undefined,lastLease = 0,lastData = 0,sequence:number|undefined;
  const clear = ():void => {canvas.getContext("2d")?.clearRect(0,0,canvas.width,canvas.height);for (const value of values) value.textContent = "Desconocido";};
  const stop = ():void => {active = false;source.disabled = true;if (timer) clearTimeout(timer);clear();resume.hidden = false;status.textContent = "Lectura detenida; no se muestran datos antiguos";void transport.setRta(sessionId,false).catch(()=>{});};
  const tick = async ():Promise<void> => {
    const state = current();if (closed || !active) return;
    if (document.hidden || !state?.connected || state.sessionId !== sessionId) {stop();return;}
    try {
      const now = performance.now();if (now-lastLease >= 1000 || lastLease === 0) {await transport.setRta(sessionId,true);lastLease = now;}
      if (closed || !active || document.hidden) return;
      const bytes = await transport.meter(6);const block = bytes ? decodeMeter(bytes,sessionId) : null;
      if (closed || !active || document.hidden || current()?.sessionId !== sessionId) return;
      if (block && block.sequence !== sequence) {
        sequence = block.sequence;lastData = performance.now();const context = canvas.getContext("2d");
        if (context) {context.clearRect(0,0,800,240);context.fillStyle = getComputedStyle(dialog).getPropertyValue("--accent").trim() || "#0078d4";for (const [index,value] of block.samples.entries()) {const height = Math.max(0,Math.min(240,(value+120)*2));context.fillRect(index*8,240-height,6,height);}}
        for (const [index,value] of block.samples.entries()) {const cell = values[index];if (cell) cell.textContent = `${value.toFixed(1)} dB`;}
        status.textContent = `${state.mode === "demo" ? "DEMO · " : ""}Datos recibidos · 100 bandas`;dialog.dataset["sequence"] = String(sequence);
      } else if (performance.now()-lastData > 2500) {clear();status.textContent = "Sin datos recientes";}
    } catch (error) {stop();failed(error);return;}
    if (!closed && active) timer = setTimeout(()=>void tick(),33);
  };
  resume.addEventListener("click",()=>{if (current()?.sessionId !== sessionId || document.hidden) return;active = true;lastLease = 0;sequence = undefined;resume.hidden = true;source.disabled = typeof observed !== "number";void tick();});
  const visibility = ():void => {if (document.hidden) stop();};document.addEventListener("visibilitychange",visibility);
  close.addEventListener("click",()=>dialog.close());
  dialog.addEventListener("close",()=>{closed = true;stop();document.removeEventListener("visibilitychange",visibility);dialog.remove();},{once:true});
  void tick();
}
