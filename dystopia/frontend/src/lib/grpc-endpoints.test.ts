import { describe, expect, it } from "vitest";
import { monolithUrl, serviceUrl } from "./grpc-endpoints";

describe("monolithUrl", () => {
  it("uses MONOLITH_URL when it is set", () => {
    const env = {
      NODE_ENV: "test",
      MONOLITH_URL: "http://127.0.0.1:50051",
    } as const;

    expect(monolithUrl(env)).toBe("http://127.0.0.1:50051");
  });

  it("falls back to the local monolith", () => {
    expect(monolithUrl({ NODE_ENV: "test" })).toBe("http://localhost:9001");
  });
});

describe("serviceUrl", () => {
  it("sends a service to the monolith when it is not listed", () => {
    const env = {
      NODE_ENV: "test",
      MONOLITH_URL: "http://127.0.0.1:50051",
      SERVER_URL: "http://127.0.0.1:50052",
      SERVER_SERVICES: "media",
    } as const;

    expect(serviceUrl("post", env)).toBe("http://127.0.0.1:50051");
  });

  it("sends a listed service to the server", () => {
    const env = {
      NODE_ENV: "test",
      MONOLITH_URL: "http://127.0.0.1:50051",
      SERVER_URL: "http://127.0.0.1:50052",
      SERVER_SERVICES: "media,review",
    } as const;

    expect(serviceUrl("review", env)).toBe("http://127.0.0.1:50052");
    expect(serviceUrl("media", env)).toBe("http://127.0.0.1:50052");
  });

  it("ignores blanks around service names", () => {
    const env = {
      NODE_ENV: "test",
      SERVER_URL: "http://s",
      SERVER_SERVICES: " media , review ,",
    } as const;

    expect(serviceUrl("review", env)).toBe("http://s");
    expect(serviceUrl("media", env)).toBe("http://s");
  });

  it("falls back to the local monolith", () => {
    expect(serviceUrl("media", { NODE_ENV: "test" })).toBe(
      "http://localhost:9001",
    );
  });

  it("treats an empty list as no routing to the server", () => {
    const env = { NODE_ENV: "test", SERVER_SERVICES: " , " } as const;

    expect(serviceUrl("media", env)).toBe("http://localhost:9001");
  });

  it("rejects an unknown service name", () => {
    const env = {
      NODE_ENV: "test",
      SERVER_URL: "http://s",
      SERVER_SERVICES: "media,reviews",
    } as const;

    expect(() => serviceUrl("media", env)).toThrow("reviews");
  });

  it("requires SERVER_URL when a service is routed to the server", () => {
    const env = { NODE_ENV: "test", SERVER_SERVICES: "media" } as const;

    expect(() => serviceUrl("post", env)).toThrow("SERVER_URL");
  });
});
