import {PlatformTransport} from "./desk-transport";
import {Store} from "./store";
import {decodeMeter} from "./meters";
import {loadPreferences,applyPreferences} from "./preferences";
const preferences = loadPreferences(); applyPreferences(preferences);
import {key, strip} from "./components";
import type {StripView} from "./components";
import type {CoreWrite, SessionMode, PresetFile} from "./types/contract";
const transport = new PlatformTransport(); const store = new Store();
const content = document.querySelector<HTMLElement>("#viewContent");
const heading = document.querySelector<HTMLElement>("#viewHeading");
const status = document.querySelector<HTMLElement>("#topStatus");
const views = new Map<string, StripView>(); let mode: SessionMode | null = null; let view = "Mezclador"; let layer = "channel"; let stopped = false;
const fxInputs = new Map<string, HTMLInputElement>(); let fxSignature = "";
const utilityInputs = new Map<string, HTMLInputElement>();
let sceneSignature = "";
const failed = (error: unknown): void => {const toast = document.querySelector<HTMLElement>("#toast"); if (toast) {toast.textContent = error instanceof Error ? error.message : "Solicitud rechazada"; toast.classList.add("show"); setTimeout(() => toast.classList.remove("show"), 5000);}};
async function write(command: Omit<CoreWrite, "sessionId">): Promise<void> {const session = store.current; if (!session?.connected || document.hidden) throw new Error("Sin estado observado o vista suspendida"); await transport.write({...command, sessionId: session.sessionId});}
function button(text: string, action: () => void): HTMLButtonElement {const result = document.createElement("button"); result.className = "button"; result.textContent = text; result.addEventListener("click", action); return result;}
function render(): void {
  if (!content) return;
  for (const item of views.values()) item.cancel(); views.clear(); content.replaceChildren();
  fxInputs.clear(); fxSignature = JSON.stringify(store.current?.fx?.map(slot => slot.algorithm));
  utilityInputs.clear();
  sceneSignature = JSON.stringify(store.current?.scenes);
  if (heading) heading.textContent = view;
  if (view === "Mezclador") {
    const toolbar = document.createElement("div"); toolbar.className = "desk-toolbar";
    for (const [kind,label] of [["channel","Entradas"],["aux","Aux"],["fxReturn","Retornos FX"],["bus","Buses"],["dca","DCA"],["matrix","Matrices"],["muteGroup","Mute groups"]]) toolbar.append(button(label ?? "", () => {layer = kind ?? "channel"; render();}));
    const consoleArea = document.createElement("div"); consoleArea.className = "desk-console";
    const bank = document.createElement("div"); bank.className = "desk-bank"; const main = document.createElement("aside"); main.className = "master-strip"; main.setAttribute("aria-label","Salida principal");
    const controls = store.current?.controls ?? []; const unique = new Map(controls.map(c => [key(c.target), c.target]));
    for (const [id,target] of unique) if (target.kind === layer || target.kind === "main") {const tile = strip(target, write, failed); views.set(id, tile); (target.kind === "main" ? main : bank).append(tile.element);}
    if (!unique.size) {const message = document.createElement("p"); message.className = "phase-notice"; message.textContent = "Sin sesión. Abre Configuración y conecta una mesa o inicia DEMO mediante core Rust."; bank.append(message);}
    consoleArea.append(bank, main); content.append(toolbar, consoleArea); update(); return;
  }
  const panel = document.createElement("section"); panel.className = "phase-notice"; content.append(panel);
  if (view === "Escenas") {
    panel.append(button("Consultar show (solo lectura)", () => {const session = store.current; if (session?.connected) void transport.readShow(session.sessionId).catch(failed);}));
    const note = document.createElement("p"); note.textContent = "Escena activa desconocida. La fila resaltada por la mesa no acredita un recall. Load/Save/Next/Undo no disponibles sin contrato por firmware."; panel.append(note);
    for (const scene of store.current?.scenes ?? []) {const row = document.createElement("p"); row.textContent = `${String(scene.index).padStart(3,"0")} · ${scene.name} · ${scene.notes}`; panel.append(row);}
    return;
  }
  if (view === "Rack FX") {
    for (const slot of store.current?.fx ?? []) {
      const title = document.createElement("h2"); title.textContent = `FX ${slot.slot} · ${slot.name}${slot.supported ? "" : " · capacidad no acreditada"}`; panel.append(title);
      for (const parameter of slot.parameters) {
        const label = document.createElement("label"); label.textContent = `${parameter.label} · normalizado 0–1 `;
        const input = document.createElement("input"); input.type = "number"; input.min = "0"; input.max = "1"; input.step = "0.001"; input.value = String(parameter.raw ?? ""); input.disabled = !store.current?.connected || parameter.raw === null;
        input.addEventListener("change", () => {const session = store.current; const current = session?.fx?.find(item => item.slot === slot.slot); if (!session?.connected || current?.algorithm === null || current?.algorithm !== slot.algorithm || !input.validity.valid) return; void transport.writeFx({sessionId:session.sessionId,slot:slot.slot,algorithm:current.algorithm,index:parameter.index,raw:Number(input.value)}).catch(failed);});
        fxInputs.set(`${slot.slot}:${parameter.index}`,input); label.append(input); panel.append(label,document.createElement("br"));
      }
    }
    if (!store.current) panel.textContent = "Sin sesión. El catálogo y estado FX proceden de core, no de una demo JavaScript.";
    return;
  }
  if (view === "Configuración") {
    if (!window.__TAURI__) {const pairing = document.createElement("input"); pairing.type = "password"; pairing.autocomplete = "off"; pairing.setAttribute("aria-label","Código temporal de emparejamiento"); panel.append(pairing,button("Emparejar bridge", () => {void transport.pair(pairing.value).then(() => {pairing.value = "";return refresh();}).then(render).catch(failed);})); const secure = document.createElement("p"); secure.textContent = window.isSecureContext ? "Contexto seguro del navegador; iOS requiere bridge accesible." : "HTTP LAN: no es contexto seguro; instalación PWA completa no acreditada. Usa HTTPS/WSS con certificado confiable."; panel.append(secure);}
    const label = document.createElement("label"); label.textContent = "IP y puerto de la mesa "; const endpoint = document.createElement("input"); endpoint.placeholder = "192.168.1.113:10023"; label.append(endpoint); panel.append(label);
    const connect = (next: SessionMode): void => {void transport.connect(next, next === "real" ? endpoint.value : null).then(() => {mode = next; store.clear(); return refresh();}).then(render).catch(failed);};
    panel.append(button("Conectar Real", () => connect("real")),button("Iniciar DEMO aislada", () => connect("demo")),button("Desconectar", () => {void transport.disconnect().then(() => {mode = null; store.clear(); render(); update();}).catch(failed);}));
    const title = document.createElement("h2"); title.textContent = "Monitor / Talkback"; panel.append(title);
    const labels: Record<string,string> = {monitor:"Monitor",talkA:"Talkback A",talkB:"Talkback B",level:"Nivel normalizado",dim:"Atenuación",mono:"Mono",mute:"Mute",latch:"Modo fijo"};
    for (const control of store.current?.controls.filter(c => ["monitor","talkA","talkB"].includes(c.target.kind)) ?? []) {
      const label = document.createElement("label"); label.textContent = `${labels[control.target.kind] ?? control.target.kind} · ${labels[control.parameter] ?? control.parameter} `;
      const input = document.createElement("input"); input.type = control.parameter === "level" ? "number" : "checkbox"; input.min = "0"; input.max = "1"; input.step = "0.01"; input.disabled = !store.current?.connected || control.observed === null;
      if (typeof control.observed === "number") input.value = String(control.observed); else input.checked = control.observed === true;
      input.addEventListener("change", () => {if (input.validity.valid) void write({target:control.target,parameter:control.parameter,value:input.type === "checkbox" ? input.checked : Number(input.value)}).catch(failed);});
      utilityInputs.set(`${key(control.target)}:${control.parameter}`,input); label.append(input); panel.append(label,document.createElement("br"));
    }
    const limitation = document.createElement("p"); limitation.textContent = "Activación Talkback y destinos, oscilador, USB y tarjeta: contrato no acreditado; no disponibles. No se implementa un driver ni integración DAW."; panel.append(limitation);
    if (window.__TAURI__) {
      const title = document.createElement("h2");title.textContent = "Presets locales versionados";
      const editor = document.createElement("textarea");editor.rows = 10;editor.cols = 40;editor.setAttribute("aria-label","Presets JSON editables; no se aplican automáticamente a la mesa");
      const file = document.createElement("input");file.type = "file";file.accept = ".tsv,.json";file.setAttribute("aria-label","Importar presets TSV legacy o JSON");
      file.addEventListener("change",()=>{const selected = file.files?.[0];if (!selected) return;void selected.text().then(text => selected.name.endsWith(".tsv") ? transport.importPresets(text) : JSON.parse(text) as PresetFile).then(value=>{editor.value = JSON.stringify(value,null,2);}).catch(failed);});
      panel.append(title,editor,file,button("Leer presets",()=>{void transport.readPresets().then(value=>{editor.value = JSON.stringify(value,null,2);}).catch(failed);}),button("Guardar nueva versión",()=>{if (!window.confirm("¿Guardar esta nueva versión de presets? Las anteriores se conservan; no se cambia la mezcla.")) return;try {void transport.savePresets(JSON.parse(editor.value) as PresetFile).catch(failed);}catch(error){failed(error);}}),button("Exportar JSON",()=>{const url = URL.createObjectURL(new Blob([editor.value],{type:"application/json"}));const anchor = document.createElement("a");anchor.href = url;anchor.download = "x32-presets-v1.json";anchor.click();setTimeout(()=>URL.revokeObjectURL(url),1000);}));
    }
    return;
  }
  const message = document.createElement("p"); message.textContent = `${view}: capacidad pendiente; no se envían órdenes desde esta vista. La función existente sigue disponible en legacy.`; panel.append(message);
  if (view === "Procesado") {const phantom = button("+48 V — preamp físico desconocido", () => {}); phantom.disabled = true; panel.append(phantom);}
  if (view === "Ruteo") {for (const name of ["Headamp: gain / +48 V", "AES50 A/B", "Card / User Routing", "XLR / Aux / P16"]) {const control = button(`${name}: firmware/parcheo desconocidos`, () => {}); control.disabled = true; panel.append(control);} }
}
function update(): void {
  const session = store.current; const text = session?.connected ? (session.mode ?? mode) === "demo" ? "DEMO · SIMULADA" : "REAL · ESTADO OBSERVADO" : "SIN CONEXIÓN";
  if (!session?.connected) {for (const input of [...fxInputs.values(),...utilityInputs.values()]) input.disabled = true;}
  for (const id of ["#topStatus","#sideStatus","#footerStatus"]) {const label = document.querySelector(id); if (label) label.textContent = text;}
  for (const [id,tile] of views) tile.update(session?.controls.filter(c => key(c.target) === id) ?? [], session?.connected ?? false);
  for (const control of session?.controls ?? []) {const input = utilityInputs.get(`${key(control.target)}:${control.parameter}`); if (input) {input.disabled = !session?.connected || control.observed === null; if (document.activeElement !== input) {if (typeof control.observed === "number") input.value = String(control.observed);else input.checked = control.observed === true;}}}
  if (view === "Escenas" && JSON.stringify(session?.scenes) !== sceneSignature) {render();return;}
  if (view === "Rack FX") {
    if (JSON.stringify(session?.fx?.map(slot => slot.algorithm)) !== fxSignature) {render(); return;}
    for (const slot of session?.fx ?? []) for (const parameter of slot.parameters) {const input = fxInputs.get(`${slot.slot}:${parameter.index}`); if (input) {input.disabled = !session?.connected || parameter.raw === null; if (document.activeElement !== input) input.value = String(parameter.raw ?? "");}}
  }
}
async function refresh(): Promise<void> {
  const next = await transport.snapshot(); if (!next) return;
  const change = store.update(next); if (change === "session") render(); else if (change === "state") update();
}
for (const nav of document.querySelectorAll<HTMLButtonElement>("[data-action=nav]")) {nav.disabled = false; nav.addEventListener("click", () => {view = nav.dataset["view"] ?? "Mezclador"; render();});}
const theme = document.querySelector<HTMLButtonElement>("#themeButton");
theme?.addEventListener("click", () => {preferences.light = !preferences.light;applyPreferences(preferences);theme.setAttribute("aria-pressed",String(preferences.light));});
const menu = document.querySelector<HTMLButtonElement>(".top-menu");
if (menu) {menu.disabled = false; menu.addEventListener("click", () => {
  const dialog = document.createElement("dialog"); dialog.className = "confirm-dialog";
  for (const [key,labelText,min,max] of [["stripWidth","Ancho de pista",90,180],["faderHeight","Recorrido de fader",150,360],["buttonHeight","Altura de botones",32,72],["knob","Tamaño de pomo",20,64],["text","Texto",12,24]] as const) {
    const label = document.createElement("label"); label.textContent = labelText; const input = document.createElement("input"); input.type = "range";input.min = String(min);input.max = String(max);input.value = String(preferences[key]);input.addEventListener("input",()=>{preferences[key] = Number(input.value);applyPreferences(preferences);});label.append(input);dialog.append(label,document.createElement("br"));
  }
  const reduced = document.createElement("input"); reduced.type = "checkbox";reduced.checked = preferences.reducedMotion;reduced.setAttribute("aria-label","Reducir animaciones");reduced.addEventListener("change",()=>{preferences.reducedMotion = reduced.checked;applyPreferences(preferences);});
  dialog.append(reduced,document.createTextNode("Reducir animaciones"),button("Cerrar",()=>{dialog.close();dialog.remove();})); document.body.append(dialog);dialog.showModal();
});}
if (status) status.textContent = "SIN CONEXIÓN";
render();
async function poll(): Promise<void> {if (stopped) return; if (!document.hidden && store.current) {try {await refresh();} catch (error) {store.clear(); for (const tile of views.values()) tile.cancel(); update(); failed(error);}} setTimeout(() => void poll(),100);}
void poll();
let lastMeter = -1; let meterSession = "";
async function pollMeters(): Promise<void> {
  if (stopped) return;
  const session = store.current;
  if (!document.hidden && view === "Mezclador" && session?.connected) {
    const bytes = await transport.meter(1); const block = bytes ? decodeMeter(bytes,session.sessionId) : null;
    if (block && (lastMeter !== block.sequence || meterSession !== session.sessionId)) {lastMeter = block.sequence;meterSession = session.sessionId;for (let index = 0; index < block.samples.length;index++) {const value = block.samples[index];if (value !== undefined) views.get(key({kind:"channel",index:index+1}))?.meter(value);}}
  }
  setTimeout(() => void pollMeters(), !document.hidden && store.current?.connected && view === "Mezclador" ? 33 : 250);
}
void pollMeters();
document.addEventListener("visibilitychange", () => {if (document.hidden) {for (const tile of views.values()) {tile.cancel();tile.update([],false);} for (const input of [...fxInputs.values(),...utilityInputs.values()]) input.disabled = true;} else if (store.current) void refresh().then(update).catch(failed);});
window.addEventListener("pagehide", () => {stopped = true; for (const tile of views.values()) tile.cancel();transport.dispose();});
