import type { CoreSnapshot } from "./types/contract";
/** Reject out-of-order snapshots; session changes invalidate local gestures. */
export class Store {
  private retired = new Set<string>();
  current: CoreSnapshot | null = null;
  update(next: CoreSnapshot): "session" | "state" | "ignored" {
    if (this.retired.has(next.sessionId)) return "ignored";
    if (this.current?.sessionId === next.sessionId && next.revision <= this.current.revision) return "ignored";
    const changed = this.current?.sessionId !== next.sessionId;
    if (changed) this.retire();
    this.current = next;
    return changed ? "session" : "state";
  }
  private retire(): void {if (this.current) this.retired.add(this.current.sessionId); if (this.retired.size > 64) {const oldest = this.retired.values().next().value; if (oldest !== undefined) this.retired.delete(oldest);}}
  clear(): void {this.retire();this.current = null;}
}
