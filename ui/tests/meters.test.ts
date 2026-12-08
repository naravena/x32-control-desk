import {test, expect} from "bun:test";
import {decodeMeter} from "../src/meters.ts";
test("binary meter rejects stale sessions, nonfinite and wrong lengths", () => {
  const packet = new ArrayBuffer(160), view = new DataView(packet);
  view.setUint32(0,0x5833324d);view.setUint16(4,1,true);view.setUint16(6,1,true);view.setUint32(8,160,true);view.setBigUint64(16,3n,true);view.setUint16(24,32,true);view.setUint16(26,1,true);
  expect(decodeMeter(packet,"3")?.samples.length).toBe(32);expect(decodeMeter(packet,"2")).toBeNull();view.setFloat32(32,NaN,true);expect(decodeMeter(packet,"3")).toBeNull();expect(decodeMeter(packet.slice(0,80),"3")).toBeNull();
});
import {MeterFreshness} from "../src/meters";
test("cached retransmissions expire without repainting unknown repeatedly",()=>{
  const freshness = new MeterFreshness();
  expect(freshness.observe(1,7,0)).toBe("new");
  expect(freshness.observe(1,7,2000)).toBe("same");
  expect(freshness.observe(1,7,2501)).toBe("expired");
  expect(freshness.observe(1,7,4000)).toBe("same");
  expect(freshness.observe(1,8,4001)).toBe("new");
  freshness.clear();expect(freshness.observe(1,null,4002)).toBe("expired");
});
