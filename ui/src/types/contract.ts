/** Contract v1 — see CONTRACT.md. No OSC addresses cross this boundary. */
export const CONTRACT_VERSION = 1 as const;
export type SessionId = string;
export type RequestId = string;
export type ChannelId = string;
export type ConnectionState = "disconnected" | "connecting" | "connected" | "unresponsive";
export type SessionMode = "real" | "demo";
export type Availability = "pending" | "available" | "unsupported";
export interface Capabilities {
  readState: Availability;
  writeMix: Availability;
  meters: Availability;
  physicalPreamp: Availability;
}
export interface Session {
  sessionId: SessionId | null;
  mode: SessionMode | null;
  connection: ConnectionState;
  capabilities: Capabilities;
}
export interface Envelope {
  version: typeof CONTRACT_VERSION;
  requestId: RequestId;
}
/** Connect never writes mixing parameters. Real connection is not implemented yet. */
export type Command = Envelope & (
  | { kind: "connect"; mode: SessionMode; endpoint: { host: string; port: number } | null }
  | { kind: "disconnect" | "snapshot"; sessionId: SessionId }
);
export interface ChannelState {
  channelId: ChannelId;
  /** null = unknown, finite dB only; negative infinity is never JSON. */
  faderDb: number | null;
  muted: boolean | null;
  observation: "observed" | "pending" | "unknown";
}
export interface Snapshot {
  kind: "snapshot";
  version: typeof CONTRACT_VERSION;
  session: Session;
  revision: number;
  channels: ChannelState[];
}
export interface Delta {
  kind: "delta";
  version: typeof CONTRACT_VERSION;
  sessionId: SessionId;
  baseRevision: number;
  revision: number;
  channels: ChannelState[];
}
export interface TransportError {
  kind: "error";
  version: typeof CONTRACT_VERSION;
  requestId: RequestId;
  sessionId: SessionId | null;
  code: "versionMismatch" | "staleSession" | "unavailable" | "invalidRequest" | "permissionDenied";
  message: string;
}
export type HostError = Pick<TransportError,"code"|"message">;
export type TransportEvent = Snapshot | Delta | TransportError;
export interface X32Transport {
  request(command: Command): Promise<Snapshot | TransportError>;
  subscribe(listener: (event: TransportEvent) => void): () => void;
}

/** Core session adapter v1, used by Tauri/bridge; no OSC paths. */
export type Target = {kind: "channel" | "aux" | "fxReturn" | "bus" | "dca" | "matrix" | "muteGroup"; index: number} | {kind:"send";index:number;bus:number} | {kind: "main" | "mono" | "monitor" | "talkA" | "talkB" | "analyzer"};
export type Parameter = "fader" | "mute" | "solo" | "name" | "color" | "level" | "dim" | "mono" | "latch" | "pan" | "source";
export type Setting = number | boolean | string;
export interface Control {target: Target; parameter: Parameter; observed: Setting | null; pending: Setting | null;outcome?:ApplyOutcome}
export interface CoreSnapshot {sessionId: string; revision: number; discreteCursor?:string; connected: boolean; writeSupported?:boolean; identity?:{name:string;model:string;firmware:string}|null; mode?: SessionMode; controls: Control[]; fx?: FxSlot[]; scenes?: SceneInfo[]; highlightedScene?: number | null; details?: DetailView | null;meterBindings?:MeterBinding[];rtaSources?:{id:number;label:string}[]}
export type MeterBlockId = 1|2|3|4|5|6|7|8|9;
export interface MeterBinding {target:Target;block:MeterBlockId;index:number;kind:"level"|"gate"|"comp";label:string}
export type DiscreteChange = {kind:"control";control:Control}|{kind:"details";view:DetailView}|{kind:"fx";slots:FxSlot[]};
export interface StateBatch {snapshot:CoreSnapshot;sessionId:string;cursor:string;resync:boolean;events:{sequence:string;change:DiscreteChange}[]}
export interface DetailView {target: Target; properties: {key:string;label:string;kind:"number"|"integer"|"boolean"|"text";minimum:number;maximum:number;unit:string;observed:Setting|null;physical?:{value:number|null;minimum:number;maximum:number;unit:string}|null}[]}
export interface DetailWrite {sessionId:string;target:Target;key:string;value:Setting;physical?:boolean}
export interface ApplyPreset {sessionId:string;target:Target;confirmed:boolean;values:Record<string,Setting>}
export interface ApplyResult {total:number;sent:number;outcome:ApplyOutcome;message:string}
export interface SceneInfo {index: number; name: string; notes: string}
export interface FxSlot {slot: number; algorithm: number | null; name: string; supported: boolean; parameters: {index: number; label: string; raw: number | null}[]}
export interface FxWrite {sessionId: string; slot: number; algorithm: number; index: number; raw: number}
export interface CoreWrite {sessionId: string; target: Target; parameter: Parameter; value: Setting}
export interface DiscoveredMixer {endpoint:string;name:string;model:string;firmware:string}
export interface PairingInfo {origin:string;width:number;modules:boolean[]}
export interface PresetFile {version: 1; presets: Record<string, Record<string, Setting>>; legacyRows: string[][]}
export interface PreampResolution {physicalId: string; affectedChannels: number[]; routingRevision: number}
export interface Confirmation {sessionId: string; routingRevision: number; physicalId: string; affectedChannels: number[]}
export interface RoutingCapability {firmware: string | null; preamp: PreampResolution | null; writeSupported: boolean; reason: string}
export type ApplyOutcome = "Observed" | "Pending" | "Unknown" | "Rejected";
export interface DeskTransport {
  discover():Promise<DiscoveredMixer[]>;
  pairingInfo():Promise<PairingInfo>;
  connect(mode: SessionMode, endpoint: string | null): Promise<void>;
  disconnect(): Promise<void>;
  snapshot(fresh?: boolean): Promise<CoreSnapshot | null>;
  write(command: CoreWrite): Promise<void>;
  writeFx(command: FxWrite): Promise<void>;
  readShow(sessionId: string): Promise<void>;
  pair(code: string): Promise<void>;
  meter(block: number): Promise<ArrayBuffer | null>;
  readPresets(): Promise<PresetFile>;
  savePresets(file: PresetFile): Promise<void>;
  importPresets(text: string): Promise<PresetFile>;
  readDetails(sessionId: string, target: Target): Promise<void>;
  writeDetail(command: DetailWrite): Promise<void>;
  applyPreset(request: ApplyPreset): Promise<ApplyResult>;
  events(sessionId: string, after: string): Promise<StateBatch>;
  setRta(sessionId:string,active:boolean):Promise<void>;
  dispose(): void;
}
