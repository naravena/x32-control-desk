import type {Target} from "./types/contract";
/** Presentation identity is independent of JSON object property order. */
export const key = (target: Target): string => target.kind === "send" ? `send:${target.index}:${target.bus}` : "index" in target ? `${target.kind}:${target.index}` : target.kind;
