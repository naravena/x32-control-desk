import {sanitize} from "./preferences-model";
import type {Preferences} from "./preferences-model";
const storageKey = "x32.ui.preferences.v1";
export function loadPreferences(): Preferences {try {return sanitize(JSON.parse(localStorage.getItem(storageKey) ?? "null"));} catch {return sanitize(null);}}
export function applyPreferences(value: Preferences): void {
  document.documentElement.classList.toggle("theme-light",value.light);
  document.documentElement.classList.toggle("reduce-motion",value.reducedMotion);
  for (const [name,number] of [["strip-width",value.stripWidth],["fader-height",value.faderHeight],["button-height",value.buttonHeight],["knob",value.knob],["text",value.text]] as const) document.documentElement.style.setProperty(`--desk-${name}`,`${number}px`);
  try {localStorage.setItem(storageKey,JSON.stringify(value));} catch { /* Storage unavailable: keep current presentation without touching mixer state. */ }
}
