import { CONTRACT_VERSION } from "./types/contract";
import type { Command, Snapshot, TransportError, TransportEvent, X32Transport } from "./types/contract";

/** Inert phase-0 adapter: no socket, no storage and no queued requests. */
export class DisconnectedTransport implements X32Transport {
  async request(command: Command): Promise<Snapshot | TransportError> {
    return {
      kind: "error",
      version: CONTRACT_VERSION,
      requestId: command.requestId,
      sessionId: null,
      code: command.version === CONTRACT_VERSION ? "unavailable" : "versionMismatch",
      message: "Transporte pendiente de implementación; no se ha enviado ninguna orden.",
    };
  }

  subscribe(_listener: (event: TransportEvent) => void): () => void {
    return () => {};
  }
}
