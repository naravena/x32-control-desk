import {test, expect} from "bun:test";
import {LatestWriter} from "../src/gestures.ts";
import {Store} from "../src/store.ts";
test("release cannot be overtaken by an in-flight fader write", async () => {
  const values: number[] = []; let release: (() => void) | undefined;
  const writer = new LatestWriter<number>(async value => {values.push(value); if (value === 1) await new Promise<void>(resolve => {release = resolve;});}, () => {});
  writer.finish(1); writer.move(2); writer.finish(3); release?.();
  await Promise.resolve(); await Promise.resolve(); expect(values).toEqual([1,3]); writer.cancel();
});
test("session cancellation discards queued values", async () => {
  const values: number[] = []; const writer = new LatestWriter<number>(async v => {values.push(v);}, () => {});
  writer.move(2); writer.cancel(); writer.finish(4); await Promise.resolve(); expect(values).toEqual([]);
});
test("presentation rejects revisions older than its current snapshot", () => {
  const store = new Store(); store.update({sessionId:"1",revision:2,connected:true,controls:[]});
  expect(store.update({sessionId:"1",revision:1,connected:true,controls:[]})).toBe("ignored");
});
test("a delayed snapshot cannot restore a retired session", () => {const store = new Store(); store.update({sessionId:"old",revision:2,connected:true,controls:[]});store.clear();store.update({sessionId:"new",revision:1,connected:true,controls:[]});expect(store.update({sessionId:"old",revision:3,connected:true,controls:[]})).toBe("ignored");});
