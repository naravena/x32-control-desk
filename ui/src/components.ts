import type {Control, CoreWrite, Target} from "./types/contract";
import {LatestWriter} from "./gestures";
export const key = (target: Target): string => JSON.stringify(target);
export interface StripView { element: HTMLElement; update(controls: Control[], connected: boolean): void; cancel(): void }
function node<K extends keyof HTMLElementTagNameMap>(tag: K, className: string, text?: string): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag); element.className = className; if (text) element.textContent = text; return element;
}
export function strip(target: Target, write: (command: Omit<CoreWrite, "sessionId">) => Promise<void>, failed: (error: unknown) => void): StripView {
  const element = node("article", "channel-tile desk-strip");
  const label = "index" in target ? `${target.kind} ${target.index}` : target.kind === "main" ? "MAIN LR" : "MONO";
  const name = node("b", "scribble", label); const value = node("output", "db", "—");
  const meter = node("meter", "accessible-meter"); meter.min = -120; meter.max = 10; meter.value = -120; meter.setAttribute("aria-label", `Medidor ${label}, no disponible`);
  const fader = node("input", "desk-fader"); fader.type = "range"; fader.min = "-90"; fader.max = "10"; fader.step = "0.1"; fader.value = "-90"; fader.disabled = true; fader.setAttribute("aria-label", `Nivel ${label} en dB`);
  const actions = node("div", "channel-actions"); const mute = node("button", "mute-button", "MUTE"); const solo = node("button", "solo-button", "SOLO");
  mute.disabled = true; solo.disabled = true; actions.append(mute, solo); element.append(name, meter, value, fader, actions);
  let active: number | null = null; let controls: Control[] = []; let writer = new LatestWriter<number>(v => write({target, parameter: "fader", value: v}), failed);
  const send = (): void => { value.textContent = `${Number(fader.value).toFixed(1)} dB`; writer.move(Number(fader.value)); };
  fader.addEventListener("pointerdown", event => {if (!fader.disabled) {active = event.pointerId; fader.setPointerCapture(event.pointerId);}});
  fader.addEventListener("input", send);
  fader.addEventListener("change", () => writer.finish(Number(fader.value)));
  fader.addEventListener("pointerup", event => {if (active === event.pointerId) {active = null; writer.finish(Number(fader.value));}});
  const cancel = (): void => {if (active !== null && fader.hasPointerCapture(active)) fader.releasePointerCapture(active); active = null; writer.cancel(); writer = new LatestWriter(v => write({target, parameter: "fader", value: v}), failed);};
  fader.addEventListener("pointercancel", cancel);
  fader.addEventListener("dblclick", () => {if (!fader.disabled) {fader.value = "0"; value.textContent = "0.0 dB"; writer.finish(0);}});
  for (const [button, parameter] of [[mute,"mute"],[solo,"solo"]] as const) button.addEventListener("click", () => {const control = controls.find(c => c.parameter === parameter); if (typeof control?.observed === "boolean") void write({target, parameter, value: !control.observed}).catch(failed);});
  return {element, cancel, update(next, connected) {
    controls = next;
    const observed = controls.find(c => c.parameter === "fader");
    fader.disabled = !connected || typeof observed?.observed !== "number";
    if (active === null && typeof observed?.observed === "number") {fader.value = String(observed.observed); value.textContent = `${observed.observed.toFixed(1)} dB${observed.pending !== null ? " · pendiente" : ""}`;}
    const title = controls.find(c => c.parameter === "name")?.observed; name.textContent = typeof title === "string" && title ? title : label;
    for (const [button, parameter] of [[mute,"mute"],[solo,"solo"]] as const) {const current = controls.find(c => c.parameter === parameter); button.disabled = !connected || typeof current?.observed !== "boolean"; button.setAttribute("aria-pressed", String(current?.observed === true));}
    if (!connected) cancel();
  }};
}
