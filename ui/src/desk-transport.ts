import type { CoreSnapshot, CoreWrite, DeskTransport, SessionMode, FxWrite, PresetFile, DetailWrite, Target, ApplyPreset, ApplyResult, StateBatch, DiscoveredMixer, PairingInfo } from "./types/contract";
import {failure,TransportFailure} from "./errors";
type Invoke = <T>(command: string, args?: Record<string, unknown>) => Promise<T>;
declare global { interface Window { __TAURI__?: {core: {invoke: Invoke}} } }
/** Local IPC or authenticated same-origin bridge; never direct UDP or TS simulation. */
export class PlatformTransport implements DeskTransport {
  private closed = false;
  private socket: WebSocket | null = null;
  private latest: CoreSnapshot | null = null;
  private lastFrame = 0;
  private meters = new Map<number, ArrayBuffer>();
  private requests = new Set<AbortController>();
  private openSocket(): void {
    if (window.__TAURI__ || this.socket || this.closed) return;
    const url = new URL("/api/ws", location.href); url.protocol = location.protocol === "https:" ? "wss:" : "ws:";
    const socket = new WebSocket(url,"x32-v1"); this.socket = socket;
    socket.binaryType = "arraybuffer";
    socket.addEventListener("message", () => {this.lastFrame = performance.now();});
    socket.addEventListener("message", event => {if (event.data instanceof ArrayBuffer) {if (event.data.byteLength >= 32 && event.data.byteLength <= 1056) this.meters.set(new DataView(event.data).getUint16(6,true),event.data); return;} if (typeof event.data !== "string") return; try {const value = JSON.parse(event.data) as CoreSnapshot; if (typeof value.sessionId === "string" && Number.isSafeInteger(value.revision) && typeof value.connected === "boolean" && Array.isArray(value.controls) && value.controls.length < 4096) {if (value.sessionId !== this.latest?.sessionId || !value.connected) this.meters.clear();this.latest = value;}} catch {socket.close();}});
    socket.addEventListener("close", () => {if (this.socket !== socket) return; this.socket = null; this.latest = null; this.meters.clear();});
  }
  private async call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
    if (this.closed) throw new Error("Transporte cerrado");
    const requestId = [...crypto.getRandomValues(new Uint8Array(16))].map(value=>value.toString(16).padStart(2,"0")).join("");const nested = (args["command"] ?? args["request"]) as {sessionId?:unknown}|undefined;const sessionId = typeof args["sessionId"] === "string" ? args["sessionId"] : typeof nested?.sessionId === "string" ? nested.sessionId : null;
    if (window.__TAURI__) {try {return await window.__TAURI__.core.invoke<T>(command, {version:1,requestId,...args});} catch (error) {throw failure(error,requestId,sessionId);}}
    const controller = new AbortController();this.requests.add(controller);const timer = setTimeout(()=>controller.abort(),3000);
    try {const response = await fetch(`/api/${command}`, {method: "POST", headers: {"Content-Type":"application/json","X-X32-Contract-Version":"1","X-X32-Request-Id":requestId}, body: JSON.stringify(args), credentials: "same-origin",signal:controller.signal});
      if (!response.ok) throw failure("Solicitud rechazada por el servidor",requestId,sessionId,response.status);
      return await response.json() as T;
    } catch (error) {throw error instanceof TransportFailure ? error : failure(error,requestId,sessionId);}
    finally {clearTimeout(timer);this.requests.delete(controller);}
  }
  private invalidate(): void {for (const request of this.requests) request.abort();this.latest = null;this.meters.clear();this.socket?.close();this.socket = null;}
  async connect(mode: SessionMode, endpoint: string | null): Promise<void> { this.invalidate(); await this.call("connect", {mode, endpoint}); }
  async disconnect(): Promise<void> { this.invalidate(); await this.call("disconnect"); }
  async snapshot(fresh = false): Promise<CoreSnapshot | null> {if (fresh) this.invalidate();if (this.latest && this.socket?.readyState === WebSocket.OPEN && performance.now() - this.lastFrame < 2000) return this.latest; if (this.latest) this.invalidate(); const snapshot = await this.call<CoreSnapshot | null>("snapshot"); this.openSocket(); return snapshot;}
  async write(command: CoreWrite): Promise<void> { await this.call("write", {command}); }
  async writeFx(command: FxWrite): Promise<void> {await this.call("write_fx", {command});}
  async readShow(sessionId: string): Promise<void> {await this.call("read_show", {sessionId});}
  async pair(code: string): Promise<void> {await this.call("pair", {code}); this.latest = null; this.openSocket();}
  readPresets(): Promise<PresetFile> {return this.call("read_presets");}
  async savePresets(file: PresetFile): Promise<void> {await this.call("save_presets",{file});}
  importPresets(text: string): Promise<PresetFile> {return this.call("import_presets",{text});}
  async readDetails(sessionId: string,target: Target): Promise<void> {await this.call("read_details",{sessionId,target});}
  async writeDetail(command: DetailWrite): Promise<void> {await this.call("write_detail",{command});}
  applyPreset(request: ApplyPreset): Promise<ApplyResult> {return this.call("apply_preset",{request});}
  events(sessionId: string,after: string): Promise<StateBatch> {return this.call("events",{sessionId,after});}
  async setRta(sessionId:string,active:boolean):Promise<void>{await this.call("set_rta",{sessionId,active});}
  async discover():Promise<DiscoveredMixer[]> {if (!window.__TAURI__) throw new Error("Descubrimiento solo desde la aplicación local");return this.call("discover");}
  async pairingInfo():Promise<PairingInfo> {if (window.__TAURI__) throw new Error("QR disponible desde el bridge web");return this.call("pairing_info");}
  async meter(block: number): Promise<ArrayBuffer | null> {if (!window.__TAURI__) return this.meters.get(block) ?? null; try {return await this.call<ArrayBuffer>("read_meter",{block});} catch {return null;}}
  dispose(): void { this.closed = true;this.invalidate(); }
}
