import {test,expect} from "bun:test";
import {sanitize} from "../src/preferences-model.ts";
test("corrupt presentation data cannot shrink text or introduce nonfinite CSS",()=>{const value=sanitize({text:3,stripWidth:Infinity,faderHeight:NaN,knob:100});expect(value.text).toBe(12);expect(value.stripWidth).toBe(110);expect(value.faderHeight).toBe(180);expect(value.knob).toBe(64);});
