const ANY_FREE_PORT = 0;
const DEV_PORT = 5173;
const PREVIEW_PORT = 4173;
const HOSTS = ['localhost', '127.0.0.1'];

export const LOCAL_ORIGINS: readonly string[] = [DEV_PORT, PREVIEW_PORT].flatMap((port) =>
  HOSTS.map((host) => `http://${host}:${port}`),
);

export function portFrom(setting: string | undefined): number {
  const port = Number(setting ?? ANY_FREE_PORT);
  if (!Number.isInteger(port) || port < 0 || port > 65_535) {
    throw new Error(`LP_AGENT_PORT is not a port: ${setting}`);
  }
  return port;
}

export function originsFrom(setting: string | undefined): readonly string[] {
  const named = (setting ?? '').split(',').map((origin) => origin.trim());
  return [...LOCAL_ORIGINS, ...named.filter((origin) => origin !== '')];
}
