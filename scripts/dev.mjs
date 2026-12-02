import { spawn } from "node:child_process";
import { homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));
const env = {
  ...process.env,
  PATH: join(homedir(), ".cargo/bin") + ":" + process.env.PATH,
};
const children = new Set();
let stopping = false;
function stop(code = 0) {
  if (stopping) return;
  stopping = true;
  for (const child of children) {
    try {
      process.kill(-child.pid, "SIGTERM");
    } catch {}
  }
  const timeout = setTimeout(() => process.exit(code), 4000);
  timeout.unref();
  Promise.all(
    [...children].map(
      (child) =>
        new Promise((resolve) => {
          if (child.exitCode !== null) resolve();
          else child.once("exit", resolve);
        }),
    ),
  ).then(() => process.exit(code));
}
function start(command, args) {
  const child = spawn(command, args, {
    cwd: root,
    env,
    stdio: "inherit",
    detached: true,
  });
  children.add(child);
  child.once("error", (error) => {
    console.error(error.message);
    stop(1);
  });
  child.once("exit", (code) => {
    children.delete(child);
    if (!stopping) stop(code || 1);
  });
  return child;
}
process.on("SIGTERM", () => stop());
process.on("SIGINT", () => stop());
const database = spawn("docker", ["compose", "up", "-d", "--wait"], {
  cwd: root,
  env,
  stdio: "inherit",
});
const ready = await new Promise((resolve) => {
  database.once("exit", resolve);
  database.once("error", () => resolve(1));
});
if (ready !== 0) process.exit(1);
start("cargo", ["run", "-p", "autonomy-server"]);
start("pnpm", ["--filter", "@autonomy/web", "dev"]);
console.log(`Web: http://127.0.0.1:${env.WEB_PORT || 5178}`);
console.log(`API: http://127.0.0.1:${env.API_PORT || 8091}`);
