import {PlatformTransport} from "./desk-transport";
import {Store} from "./store";
import {decodeMeter,MeterFreshness} from "./meters";
import {openRta} from "./rta";
import {loadPreferences,applyPreferences} from "./preferences";
const preferences = loadPreferences(); applyPreferences(preferences);
import {key, strip} from "./components";
import type {StripView} from "./components";
import type {CoreWrite, SessionMode, PresetFile, CoreSnapshot, MeterBinding} from "./types/contract";
const transport = new PlatformTransport(); const store = new Store();
const content = document.querySelector<HTMLElement>("#viewContent");
const heading = document.querySelector<HTMLElement>("#viewHeading");
const status = document.querySelector<HTMLElement>("#topStatus");
const views = new Map<string, StripView>(); let mode: SessionMode | null = null; let view = "Mezclador"; let layer = "channel"; let stopped = false;
let sendBus = 1;
const lastMeters = new MeterFreshness();let meterSession = "";
let discreteCursor = "0";let pollDelay = 100;
const fxInputs = new Map<string, HTMLInputElement>(); let fxSignature = "";
const utilityInputs = new Map<string, HTMLInputElement>();
const detailInputs = new Map<string,HTMLInputElement>();let detailSignature = "";
let sceneSignature = "";
const failed = (error: unknown): void => {const toast = document.querySelector<HTMLElement>("#toast"); if (toast) {toast.textContent = error instanceof Error ? error.message : "Solicitud rechazada"; toast.classList.add("show"); setTimeout(() => toast.classList.remove("show"), 5000);}};
async function write(command: Omit<CoreWrite, "sessionId">): Promise<void> {const session = store.current; if (!session?.connected || session.writeSupported === false || document.hidden) throw new Error("Sin estado/capacidad conocidos o vista suspendida"); await transport.write({...command, sessionId: session.sessionId});}
function button(text: string, action: () => void): HTMLButtonElement {const result = document.createElement("button"); result.className = "button"; result.textContent = text; result.addEventListener("click", action); return result;}
function render(): void {
  if (!content) return;
  lastMeters.clear();
  for (const nav of document.querySelectorAll<HTMLButtonElement>(".nav-item,.subnav-item")) {const selected = nav.dataset["view"] === view;nav.classList.toggle("selected",selected);if (selected) nav.setAttribute("aria-current","page");else nav.removeAttribute("aria-current");}
  const sofState = document.querySelector("#sofState");if (sofState) sofState.textContent = layer === "send" ? `BUS ${sendBus}` : "NO";
  for (const item of views.values()) item.cancel(); views.clear(); content.replaceChildren();
  fxInputs.clear(); fxSignature = JSON.stringify(store.current?.fx?.map(slot => slot.algorithm));
  utilityInputs.clear();
  detailInputs.clear();detailSignature = store.current?.details ? key(store.current.details.target) : "";
  sceneSignature = JSON.stringify(store.current?.scenes);
  if (heading) heading.textContent = view;
  if (view === "Mezclador") {
    const available = store.current?.controls ?? [];
    if (layer === "channel" && !available.some(control=>control.target.kind === "channel") && available.some(control=>control.target.kind === "send")) layer = "send";
    const toolbar = document.createElement("div"); toolbar.className = "desk-toolbar";
    const rta = button("RTA",()=>openRta(transport,()=>store.current,failed));rta.disabled = !store.current?.connected || !store.current.rtaSources?.length;toolbar.append(rta);
    for (const [kind,label] of [["channel","Entradas"],["aux","Aux"],["fxReturn","Retornos FX"],["bus","Buses"],["dca","DCA"],["matrix","Matrices"],["muteGroup","Mute groups"],["send","Envíos en fader"]]) toolbar.append(button(label ?? "", () => {layer = kind ?? "channel"; render();}));
    if (layer === "send") {const label = document.createElement("label");label.textContent = "ENVIANDO A BUS ";const select = document.createElement("select");const buses = new Set((store.current?.controls ?? []).flatMap(c=>c.target.kind === "send" ? [c.target.bus] : []));if (!buses.has(sendBus)) sendBus = buses.values().next().value ?? 1;for (const bus of buses) {const option = document.createElement("option");option.value = String(bus);option.textContent = String(bus);option.selected = bus === sendBus;select.append(option);}select.addEventListener("change",()=>{sendBus = Number(select.value);render();});label.append(select);toolbar.append(label);}
    const consoleArea = document.createElement("div"); consoleArea.className = "desk-console";
    const bank = document.createElement("div"); bank.className = "desk-bank"; const main = document.createElement("aside"); main.className = "master-strip"; main.setAttribute("aria-label","Salida principal");
    const controls = store.current?.controls ?? []; const unique = new Map(controls.map(c => [key(c.target), c.target]));
    for (const [id,target] of unique) if ((target.kind === layer && (target.kind !== "send" || target.bus === sendBus)) || target.kind === "main") {const tile = strip(target, write, failed); views.set(id, tile); (target.kind === "main" ? main : bank).append(tile.element);}
    if (!unique.size) {const message = document.createElement("p"); message.className = "phase-notice"; message.textContent = "Sin sesión. Abre Configuración y conecta una mesa o inicia DEMO mediante core Rust."; bank.append(message);}
    consoleArea.append(bank);if (controls.some(control=>control.target.kind === "main")) consoleArea.append(main); content.append(toolbar, consoleArea); update(); return;
  }
  const panel = document.createElement("section"); panel.className = "phase-notice"; content.append(panel);
  if (view === "Procesado") {
    panel.append(button("Volver al mezclador",()=>{view = "Mezclador";render();}));
    const select = document.createElement("select");select.setAttribute("aria-label","Canal o bus para procesado");
    const targets = new Map((store.current?.controls ?? []).filter(c=>c.target.kind === "channel" || c.target.kind === "bus").map(c=>[key(c.target),c.target]));
    for (const [id,target] of targets) {const option = document.createElement("option");option.value = id;option.textContent = `${target.kind === "channel" ? "Canal" : "Bus"} ${"index" in target ? target.index : ""}`;option.selected = id === detailSignature;select.append(option);}
    panel.append(select,button("Leer procesado",()=>{const session = store.current; const target = targets.get(select.value);if (session?.connected && target) void transport.readDetails(session.sessionId,target).catch(failed);}));
    const detail = store.current?.details;
    if (detail) {
      const notice = document.createElement("p");notice.textContent = "Escalas físicas calculadas por core; los índices/máscaras se indican aparte. Curva DSP exacta pendiente de acreditar; sin ganancia analógica ni +48 V.";panel.append(notice);
      for (const property of detail.properties) {
        const label = document.createElement("label");label.textContent = `${property.label} · ${property.physical?.unit ?? property.unit} `;
        const input = document.createElement("input");input.type = property.kind === "boolean" ? "checkbox" : property.kind === "text" ? "text" : "number";input.maxLength = 12;input.min = String(property.physical?.minimum ?? property.minimum);input.max = String(property.physical?.maximum ?? property.maximum);input.step = property.kind === "integer" ? "1" : "any";input.disabled = !store.current?.connected || store.current?.writeSupported === false || property.observed === null;
        if (property.kind === "text") input.value = String(property.observed ?? "");else if (typeof property.observed === "number") input.value = String(property.physical?.value ?? property.observed);else input.checked = property.observed === true;
        input.addEventListener("change",()=>{const session = store.current;if (!session?.connected || session.writeSupported === false || document.hidden || !input.validity.valid) return;void transport.writeDetail({sessionId:session.sessionId,target:detail.target,key:property.key,value:input.type === "checkbox" ? input.checked : input.type === "text" ? input.value : Number(input.value),physical:property.physical != null}).catch(failed);});
        detailInputs.set(property.key,input);label.append(input);panel.append(label,document.createElement("br"));
      }
    }
    return;
  }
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
        const input = document.createElement("input"); input.type = "number"; input.min = "0"; input.max = "1"; input.step = "0.001"; input.value = String(parameter.raw ?? ""); input.disabled = !store.current?.connected || store.current?.writeSupported === false || parameter.raw === null;
        input.addEventListener("change", () => {const session = store.current; const current = session?.fx?.find(item => item.slot === slot.slot); if (!session?.connected || session.writeSupported === false || current?.algorithm === null || current?.algorithm !== slot.algorithm || !input.validity.valid) return; void transport.writeFx({sessionId:session.sessionId,slot:slot.slot,algorithm:current.algorithm,index:parameter.index,raw:Number(input.value)}).catch(failed);});
        fxInputs.set(`${slot.slot}:${parameter.index}`,input); label.append(input); panel.append(label,document.createElement("br"));
      }
    }
    if (!store.current) panel.textContent = "Sin sesión. El catálogo y estado FX proceden de core, no de una demo JavaScript.";
    return;
  }
  if (view === "Configuración") {
    if (!window.__TAURI__) panel.append(button("Mostrar QR de acceso al bridge",()=>{void transport.pairingInfo().then(info=>{if (!Number.isInteger(info.width) || info.width<21 || info.width>177 || info.modules.length!==info.width**2 || new URL(info.origin).origin!==location.origin) throw new Error("QR inválido");const dialog = document.createElement("dialog");dialog.className = "confirm-dialog pairing-dialog";const canvas = document.createElement("canvas");canvas.width = canvas.height = (info.width+8)*5;canvas.style.maxWidth = "100%";canvas.setAttribute("aria-hidden","true");const context = canvas.getContext("2d");if (context) {context.fillStyle = "white";context.fillRect(0,0,canvas.width,canvas.height);context.fillStyle = "black";for (const [index,dark] of info.modules.entries()) if (dark) context.fillRect((index%info.width+4)*5,(Math.floor(index/info.width)+4)*5,5,5);}const link = document.createElement("a");link.href = info.origin;link.textContent = info.origin;const note = document.createElement("p");note.textContent = "Escanea para abrir el bridge. Introduce aparte el código temporal que facilita el operador para tu rol/bus. El QR no contiene credenciales. Una dirección loopback no es accesible desde otro dispositivo.";dialog.append(canvas,link,note,button("Cerrar",()=>dialog.close()));dialog.addEventListener("close",()=>dialog.remove(),{once:true});document.body.append(dialog);dialog.showModal();}).catch(failed);}));
    if (!window.__TAURI__) {const pairing = document.createElement("input"); pairing.type = "password"; pairing.autocomplete = "off"; pairing.setAttribute("aria-label","Código temporal de emparejamiento"); panel.append(pairing,button("Emparejar bridge", () => {void transport.pair(pairing.value).then(() => {pairing.value = "";return refresh();}).then(render).catch(failed);})); const secure = document.createElement("p"); secure.textContent = window.isSecureContext ? "Contexto seguro del navegador; iOS requiere bridge accesible." : "HTTP LAN: no es contexto seguro; instalación PWA completa no acreditada. Usa HTTPS/WSS con certificado confiable."; panel.append(secure);}
    const label = document.createElement("label"); label.textContent = "IP y puerto de la mesa "; const endpoint = document.createElement("input"); endpoint.placeholder = "192.168.1.113:10023"; label.append(endpoint); panel.append(label);
    if (window.__TAURI__) {const found = document.createElement("div");const search = button("Buscar mesas (solo lectura)",()=>{search.disabled = true;found.textContent = "Consultando durante un segundo…";void transport.discover().then(mixers=>{found.replaceChildren();if (!mixers.length) found.textContent = "Sin respuestas; puedes usar la IP manual. Revisa interfaz/firewall si procede.";for (const mixer of mixers) found.append(button(`${mixer.name} · ${mixer.model} · ${mixer.firmware} · ${mixer.endpoint}`,()=>{endpoint.value = mixer.endpoint;}));}).catch(failed).finally(()=>{search.disabled = false;});});panel.append(search,found);}
    const connect = (next: SessionMode): void => {void transport.connect(next, next === "real" ? endpoint.value : null).then(() => {mode = next; store.clear(); return refresh();}).then(render).catch(failed);};
    panel.append(button("Conectar Real", () => connect("real")),button("Iniciar DEMO aislada", () => connect("demo")),button("Desconectar", () => {void transport.disconnect().then(() => {mode = null; store.clear(); render(); update();}).catch(failed);}));
    const title = document.createElement("h2"); title.textContent = "Monitor / Talkback"; panel.append(title);
    const labels: Record<string,string> = {monitor:"Monitor",talkA:"Talkback A",talkB:"Talkback B",level:"Nivel normalizado",dim:"Atenuación",mono:"Mono",mute:"Mute",latch:"Modo fijo"};
    for (const control of store.current?.controls.filter(c => ["monitor","talkA","talkB"].includes(c.target.kind)) ?? []) {
      const label = document.createElement("label"); label.textContent = `${labels[control.target.kind] ?? control.target.kind} · ${labels[control.parameter] ?? control.parameter} `;
      const input = document.createElement("input"); input.type = control.parameter === "level" ? "number" : "checkbox"; input.min = "0"; input.max = "1"; input.step = "0.01"; input.disabled = !store.current?.connected || store.current?.writeSupported === false || control.observed === null;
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
      panel.append(button("Aplicar preset al procesado leído",()=>{try {const session = store.current; const detail = session?.details;if (!session?.connected || session.writeSupported === false || !detail) throw new Error("Lee primero el procesado del canal o bus");const file = JSON.parse(editor.value) as PresetFile;const name = window.prompt(`Nombre del preset: ${Object.keys(file.presets).join(", ")}`);if (!name) return;const values = file.presets[name];if (!values) throw new Error("Preset no encontrado");const destination = `${detail.target.kind === "channel" ? "Canal" : "Bus"} ${"index" in detail.target ? detail.target.index : ""}`;if (!window.confirm(`¿Aplicar «${name}» a ${destination}? Se revalida el destino y cada campo. UDP puede dar resultado parcial; no hay reintentos ni Undo nativo.`)) return;void transport.applyPreset({sessionId:session.sessionId,target:detail.target,confirmed:true,values}).then(result=>failed(new Error(`${result.sent}/${result.total}: ${result.message}`))).catch(failed);}catch(error){failed(error);}}));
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
  const identity = document.querySelector<HTMLElement>(".connection-copy small");if (identity) identity.textContent = session?.identity ? `${session.identity.model} · ${session.identity.firmware}${session.writeSupported ? "" : " · solo lectura"}` : "Modelo/capacidad desconocidos";
  for (const [id,label] of [["footerModel",session?.identity?.model ?? "Modelo desconocido"],["footerFirmware",session?.identity ? `Firmware ${session.identity.firmware}` : "Firmware desconocido"],["footerMeters",session?.connected ? "Medición caduca sin datos · RTA bajo demanda" : "Medición desconocida"]]) {const field = document.getElementById(id ?? "");if (field) field.textContent = label ?? "";}
  if (!session?.connected) {for (const input of [...fxInputs.values(),...utilityInputs.values(),...detailInputs.values()]) input.disabled = true;}
  for (const id of ["#topStatus","#sideStatus","#footerStatus"]) {const label = document.querySelector(id); if (label) label.textContent = text;}
  for (const [id,tile] of views) tile.update(session?.controls.filter(c => key(c.target) === id) ?? [], Boolean(session?.connected && session.writeSupported !== false));
  for (const control of session?.controls ?? []) {const input = utilityInputs.get(`${key(control.target)}:${control.parameter}`); if (input) {input.disabled = !session?.connected || session?.writeSupported === false || control.observed === null; if (document.activeElement !== input) {if (typeof control.observed === "number") input.value = String(control.observed);else input.checked = control.observed === true;}}}
  if (view === "Escenas" && JSON.stringify(session?.scenes) !== sceneSignature) {render();return;}
  if (view === "Procesado") {if ((session?.details ? key(session.details.target) : "") !== detailSignature) {render();return;}for (const property of session?.details?.properties ?? []) {const input = detailInputs.get(property.key);if (input) {input.disabled = !session?.connected || session?.writeSupported === false || property.observed === null;if (document.activeElement !== input) {if (property.kind === "text") input.value = String(property.observed ?? "");else if (typeof property.observed === "number") input.value = String(property.physical?.value ?? property.observed);else input.checked = property.observed === true;}}}}
  if (view === "Rack FX") {
    if (JSON.stringify(session?.fx?.map(slot => slot.algorithm)) !== fxSignature) {render(); return;}
    for (const slot of session?.fx ?? []) for (const parameter of slot.parameters) {const input = fxInputs.get(`${slot.slot}:${parameter.index}`); if (input) {input.disabled = !session?.connected || session?.writeSupported === false || parameter.raw === null; if (document.activeElement !== input) input.value = String(parameter.raw ?? "");}}
  }
}
async function refresh(fresh = false): Promise<void> {
  const next = await transport.snapshot(fresh); if (!next) {store.clear();mode = null;discreteCursor = "0";update();return;}
  mode = next.mode ?? mode;discreteCursor = next.discreteCursor ?? "0";
  const change = store.update(next); if (change === "session") render(); else if (change === "state") update();
}
for (const nav of document.querySelectorAll<HTMLButtonElement>("[data-action=nav]")) {nav.disabled = false; nav.addEventListener("click", () => {view = nav.dataset["view"] ?? "Mezclador"; render();});}
const theme = document.querySelector<HTMLButtonElement>("#themeButton");
const sof = document.querySelector<HTMLButtonElement>("#sofTop");if (sof) {sof.disabled = false;sof.addEventListener("click",()=>{view = "Mezclador";layer = layer === "send" ? "channel" : "send";render();});}
theme?.addEventListener("click", () => {preferences.light = !preferences.light;applyPreferences(preferences);lastMeters.clear();theme.setAttribute("aria-pressed",String(preferences.light));});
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
async function poll(): Promise<void> {
  if (stopped) return;
  if (!document.hidden && (store.current || mode !== null)) {
    try {
      const current = store.current;
      if (!current) await refresh(true);
      else {
        const batch = await transport.events(current.sessionId,discreteCursor);
        if (batch.sessionId === store.current?.sessionId) {
          if (!batch.resync) for (const event of batch.events) {if (BigInt(event.sequence) <= BigInt(discreteCursor)) continue;const state:CoreSnapshot|null = store.current;if (!state) break; const change = event.change;
            if (change.kind === "control") {const index = state.controls.findIndex(control=>key(control.target) === key(change.control.target) && control.parameter === change.control.parameter);if (index >= 0) state.controls[index] = change.control;}
            else if (change.kind === "details") state.details = change.view;else state.fx = change.slots;
            discreteCursor = event.sequence;update();
          }
          discreteCursor = batch.cursor; const changed = store.update(batch.snapshot);if (changed === "session") render();else update();
        }
      }
      pollDelay = 100;
    } catch (error) {try {await refresh(true);} catch {store.clear();for (const tile of views.values()) tile.cancel();update();}pollDelay = Math.min(5000,pollDelay*2);if (pollDelay === 200) failed(error);}
  }
  setTimeout(() => void poll(),document.hidden ? 500 : pollDelay);
}
void poll();
async function pollMeters(): Promise<void> {
  if (stopped) return;
  const session = store.current;
  if (!document.hidden && view === "Mezclador" && session?.connected) {
    if (meterSession !== session.sessionId) {lastMeters.clear();meterSession = session.sessionId;}
    const groups = new Map<number,MeterBinding[]>();for (const binding of session.meterBindings ?? []) if (views.has(key(binding.target))) {const group = groups.get(binding.block) ?? [];group.push(binding);groups.set(binding.block,group);}
    for (const [number,bindings] of groups) {
      const bytes = await transport.meter(number);if (store.current?.sessionId !== session.sessionId || document.hidden) continue;
      const block = bytes ? decodeMeter(bytes,session.sessionId) : null;const fresh = lastMeters.observe(number,block?.sequence ?? null,performance.now());if (fresh === "same") continue;
      if (fresh === "expired") {for (const binding of bindings) {const tile = views.get(key(binding.target));if (binding.kind === "level") tile?.meter(null,binding.label);else tile?.reduction(binding.kind,null,binding.label);}continue;}
      if (!block) continue;
      for (const binding of bindings) {const value = block.samples[binding.index],tile = views.get(key(binding.target));if (value === undefined || !tile) continue;if (binding.kind === "level") tile.meter(value,binding.label);else tile.reduction(binding.kind,value,binding.label);}
    }
  }
  setTimeout(() => void pollMeters(), !document.hidden && store.current?.connected && view === "Mezclador" ? 33 : 250);
}
void pollMeters();
document.addEventListener("visibilitychange", () => {if (document.hidden) {for (const tile of views.values()) {tile.cancel();tile.update([],false);} for (const input of [...fxInputs.values(),...utilityInputs.values(),...detailInputs.values()]) input.disabled = true;} else if (store.current) void refresh(true).then(update).catch(failed);});
window.addEventListener("pagehide", () => {stopped = true; for (const tile of views.values()) tile.cancel();transport.dispose();});
