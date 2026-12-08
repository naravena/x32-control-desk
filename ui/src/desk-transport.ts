import type { CoreSnapshot, CoreWrite, DeskTransport, SessionMode, FxWrite } from "./types/contract";
type Invoke = <T>(command: string, args?: Record<string, unknown>) => Promise<T>;
declare global { interface Window { __TAURI__?: {core: {invoke: Invoke}} } }
/** Local IPC or authenticated same-origin bridge; never direct UDP or TS simulation. */
export class PlatformTransport implements DeskTransport {
  private closed = false;
  private async call<T>(command: string, args: Record<string, unknown> = {}): Promise<T> {
    if (this.closed) throw new Error("Transporte cerrado");
    if (window.__TAURI__) return window.__TAURI__.core.invoke<T>(command, args);
    const response = await fetch(`/api/${command}`, {method: "POST", headers: {"Content-Type":"application/json"}, body: JSON.stringify(args), credentials: "same-origin"});
    if (!response.ok) throw new Error(response.status === 404 ? "Requiere Tauri o bridge iniciado explícitamente" : "Solicitud rechazada por el servidor");
    return await response.json() as T;
  }
  async connect(mode: SessionMode, endpoint: string | null): Promise<void> { await this.call("connect", {mode, endpoint}); }
  async disconnect(): Promise<void> { await this.call("disconnect"); }
  snapshot(): Promise<CoreSnapshot | null> { return this.call("snapshot"); }
  async write(command: CoreWrite): Promise<void> { await this.call("write", {command}); }
  async writeFx(command: FxWrite): Promise<void> {await this.call("write_fx", {command});}
  async readShow(sessionId: string): Promise<void> {await this.call("read_show", {sessionId});}
  dispose(): void { this.closed = true; }
}
