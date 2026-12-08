export interface Preferences {version:1; light:boolean; stripWidth:number; faderHeight:number; buttonHeight:number; knob:number; text:number; reducedMotion:boolean}
const defaults: Preferences = {version:1,light:false,stripWidth:110,faderHeight:180,buttonHeight:36,knob:28,text:14,reducedMotion:false};
export function sanitize(value: unknown): Preferences {
  if (!value || typeof value !== "object") return {...defaults};
  const record = value as Record<string,unknown>;
  const number = (key: keyof Preferences, min: number, max: number): number => {const value = record[key]; return typeof value === "number" && Number.isFinite(value) ? Math.min(max,Math.max(min,value)) : Number(defaults[key]);};
  return {version:1,light:record["light"] === true,stripWidth:number("stripWidth",90,180),faderHeight:number("faderHeight",150,360),buttonHeight:number("buttonHeight",32,72),knob:number("knob",20,64),text:number("text",12,24),reducedMotion:record["reducedMotion"] === true};
}
