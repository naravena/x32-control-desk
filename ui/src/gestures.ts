/** One in-flight write, latest absolute value only, final release never overtaken. */
export class LatestWriter<T> {
  private pending: T | undefined;
  private running = false;
  private cancelled = false;
  private timer: ReturnType<typeof setTimeout> | undefined;
  constructor(private readonly send: (value: T) => Promise<void>, private readonly failed: (error: unknown) => void) {}
  move(value: T): void {
    if (this.cancelled) return;
    this.pending = value;
    this.timer ??= setTimeout(() => {this.timer = undefined; void this.drain();}, 33);
  }
  finish(value: T): void {if (this.timer) clearTimeout(this.timer); this.timer = undefined; this.pending = value; void this.drain();}
  cancel(): void { this.cancelled = true; this.pending = undefined; if (this.timer) clearTimeout(this.timer); }
  private async drain(): Promise<void> {
    if (this.running || this.cancelled) return;
    this.running = true;
    try {while (this.pending !== undefined && !this.cancelled) {const value = this.pending; this.pending = undefined; await this.send(value);}}
    catch (error) {this.pending = undefined; this.failed(error);}
    finally {this.running = false;}
  }
}
