export interface MeterBlock {block: number; sequence: number; samples: Float32Array}
/** A retransmitted cached frame is not a new measurement. */
export class MeterFreshness {
  private blocks = new Map<number,{sequence:number|null;at:number;expired:boolean}>();
  clear():void {this.blocks.clear();}
  observe(number:number,sequence:number|null,now:number):"new"|"same"|"expired" {
    const previous = this.blocks.get(number);
    if (sequence !== null && sequence !== previous?.sequence) {this.blocks.set(number,{sequence,at:now,expired:false});return "new";}
    if (!previous || !previous.expired && now-previous.at>2500) {this.blocks.set(number,{sequence:previous?.sequence ?? null,at:previous?.at ?? now,expired:true});return "expired";}
    return "same";
  }
}
/** Own protocol only. No raw OSC blobs or assumptions about their samples. */
export function decodeMeter(bytes: ArrayBuffer, sessionId: string): MeterBlock | null {
  if (bytes.byteLength < 32 || bytes.byteLength > 1056) return null;
  const view = new DataView(bytes);
  if (view.getUint32(0,false) !== 0x5833324d || view.getUint16(4,true) !== 1 || view.getUint32(8,true) !== bytes.byteLength || view.getBigUint64(16,true).toString() !== sessionId || view.getUint32(28,true) !== 0) return null;
  const block = view.getUint16(6,true), count = view.getUint16(24,true), unit = view.getUint16(26,true);
  const counts = [0,32,32,32,25,24,100,24,1,1];
  if (counts[block] !== count || bytes.byteLength !== 32 + count * 4 || unit !== (block === 1 || block === 4 || block === 7 || block === 8 ? 1 : block === 6 ? 3 : 2)) return null;
  const samples = new Float32Array(count); for (let index = 0; index < count; index++) {const value = view.getFloat32(32+index*4,true); if (!Number.isFinite(value)) return null; samples[index] = value;}
  return {block, sequence:view.getUint32(12,true),samples};
}
