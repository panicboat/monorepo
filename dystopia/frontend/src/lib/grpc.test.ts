import { describe, expect, it } from "vitest";
import { transportFor } from "./grpc";

describe("transportFor", () => {
  it("routes every client of a service together", () => {
    const env = {
      NODE_ENV: "test",
      MONOLITH_URL: "http://127.0.0.1:50051",
      SERVER_URL: "http://127.0.0.1:50052",
      SERVER_SERVICES: "post",
    } as const;

    const first = transportFor("post", env);

    expect(transportFor("post", env)).toBe(first);
    expect(transportFor("post", env)).toBe(first);
    expect(transportFor("media", env)).not.toBe(first);
  });

  it("shares one transport per destination", () => {
    const env = {
      NODE_ENV: "test",
      MONOLITH_URL: "http://127.0.0.1:50051",
      SERVER_URL: "http://127.0.0.1:50052",
      SERVER_SERVICES: "media,review",
    } as const;

    expect(transportFor("media", env)).toBe(transportFor("review", env));
    expect(transportFor("post", env)).toBe(transportFor("identity", env));
  });
});
