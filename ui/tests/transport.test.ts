import { expect, test } from "bun:test";
import { DisconnectedTransport } from "../src/transport.ts";
import { CONTRACT_VERSION } from "../src/types/contract.ts";

test("real and DEMO connection requests stay unavailable without a session", async () => {
  const transport = new DisconnectedTransport();
  for (const mode of ["real", "demo"] as const) {
    const response = await transport.request({
      version: CONTRACT_VERSION, requestId: `connect-${mode}`, kind: "connect", mode,
      endpoint: mode === "real" ? { host: "127.0.0.1", port: 10023 } : null,
    });
    expect(response.kind).toBe("error");
    if (response.kind === "error") {
      expect(response.code).toBe("unavailable");
      expect(response.sessionId).toBeNull();
    }
  }
});
