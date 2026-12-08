import type { CoreSnapshot } from "./types/contract";
/** Reject out-of-order snapshots; session changes invalidate local gestures. */
export class Store {
  current: CoreSnapshot | null = null;
  update(next: CoreSnapshot): "session" | "state" | "ignored" {
    if (this.current?.sessionId === next.sessionId && next.revision <= this.current.revision) return "ignored";
    const changed = this.current?.sessionId !== next.sessionId;
    this.current = next;
    return changed ? "session" : "state";
  }
  clear(): void {this.current = null;}
}
