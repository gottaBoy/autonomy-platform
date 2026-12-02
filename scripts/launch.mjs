import { spawn, execFileSync } from "node:child_process";
import { createServer } from "node:net";
import {
  mkdirSync,
  openSync,
  closeSync,
  readFileSync,
  writeFileSync,
  existsSync,
} from "node:fs";
import { fileURLToPath } from "node:url";
import { join } from "node:path";

const root = fileURLToPath(new URL("../", import.meta.url));
const local = join(root, ".local");
mkdirSync(local, { recursive: true });
const file = join(local, "process.json");
function owned(pid) {
  try {
    return execFileSync("ps", ["-p", String(pid), "-o", "args="], {
      encoding: "utf8",
    }).includes(join(root, "scripts/dev.mjs"));
  } catch {
    return false;
  }
}
if (existsSync(file)) {
  const previous = JSON.parse(readFileSync(file, "utf8"));
  if (owned(previous.pid)) {
    console.log(`Already running: ${previous.url}`);
    process.exit(0);
  }
}
async function free(start) {
  for (let port = start; port < start + 40; port++) {
    const available = await new Promise((resolve) => {
      const server = createServer();
      server.once("error", () => resolve(false));
      server.listen(port, "127.0.0.1", () => server.close(() => resolve(true)));
    });
    if (available) return port;
  }
  throw new Error("No free port in requested range");
}
const api = await free(Number(process.env.API_PORT || 8091));
const web = await free(Number(process.env.WEB_PORT || 5178));
const fd = openSync(join(local, "dev.log"), "a");
const child = spawn(process.execPath, [join(root, "scripts/dev.mjs")], {
  cwd: root,
  env: { ...process.env, API_PORT: String(api), WEB_PORT: String(web) },
  detached: true,
  stdio: ["ignore", fd, fd],
});
closeSync(fd);
child.unref();
const info = {
  pid: child.pid,
  url: `http://127.0.0.1:${web}`,
  api: `http://127.0.0.1:${api}`,
};
writeFileSync(file, JSON.stringify(info, null, 2));
for (let i = 0; i < 120; i++) {
  if (!owned(child.pid))
    throw new Error("Local services exited; inspect .local/dev.log");
  try {
    const [health, front] = await Promise.all([
      fetch(`${info.api}/healthz`, { signal: AbortSignal.timeout(1500) }),
      fetch(info.url, { signal: AbortSignal.timeout(1500) }),
    ]);
    if (health.ok && front.ok) {
      console.log(JSON.stringify(info, null, 2));
      process.exit(0);
    }
  } catch {}
  await new Promise((resolve) => setTimeout(resolve, 1000));
}
process.kill(child.pid, "SIGTERM");
throw new Error("Startup timed out; inspect .local/dev.log");
