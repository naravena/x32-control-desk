import {test,expect} from "bun:test";
import {key} from "../src/identity.ts";
test("entity identity survives Rust JSON map sorting across transports",()=>{expect(key({kind:"channel",index:1})).toBe(key({index:1,kind:"channel"}));expect(key({kind:"send",index:1,bus:16})).toBe(key({bus:16,index:1,kind:"send"}));expect(key({kind:"send",index:1,bus:16})).not.toBe(key({kind:"send",index:1,bus:15}));});
