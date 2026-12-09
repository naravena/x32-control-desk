import {test,expect} from "bun:test";
import {failure} from "../src/errors";
test("error identity is explicit and permission is never inferred from text",()=>{
  expect(failure({code:"staleSession",message:"Sesión caducada"},"r1","s1").details).toMatchObject({code:"staleSession",requestId:"r1",sessionId:"s1",version:1});
  expect(failure("permissionDenied","r2",null).details.code).toBe("unavailable");
  expect(failure(null,"r3",null,403).details.code).toBe("permissionDenied");
});
