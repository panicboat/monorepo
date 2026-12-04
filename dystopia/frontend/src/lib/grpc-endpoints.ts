const SERVICE_NAMES = [
  "bookmarks",
  "discovery",
  "feed",
  "footprints",
  "identity",
  "karte",
  "media",
  "messaging",
  "notifications",
  "post",
  "profile",
  "report",
  "review",
  "schedule",
  "social",
] as const;

export type ServiceName = (typeof SERVICE_NAMES)[number];

export function monolithUrl(env: NodeJS.ProcessEnv): string {
  return env.MONOLITH_URL || "http://localhost:9001";
}

function isServiceName(name: string): name is ServiceName {
  return (SERVICE_NAMES as readonly string[]).includes(name);
}

function serverServices(env: NodeJS.ProcessEnv): ServiceName[] {
  const names = (env.SERVER_SERVICES ?? "")
    .split(",")
    .map((name) => name.trim())
    .filter((name) => name !== "");

  return names.map((name) => {
    if (!isServiceName(name)) {
      throw new Error(`SERVER_SERVICES lists an unknown service: ${name}`);
    }
    return name;
  });
}

export function serviceUrl(
  service: ServiceName,
  env: NodeJS.ProcessEnv,
): string {
  const listed = serverServices(env);
  if (listed.length === 0) return monolithUrl(env);
  if (!env.SERVER_URL) {
    throw new Error(
      "SERVER_URL is required when SERVER_SERVICES lists a service",
    );
  }
  return listed.includes(service) ? env.SERVER_URL : monolithUrl(env);
}
