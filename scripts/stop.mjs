import { execFileSync } from "node:child_process";
import { readFileSync, unlinkSync, existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { join } from "node:path";
const root = fileURLToPath(new URL("../", import.meta.url));
const file = join(root, ".local/process.json");
if (!existsSync(file)) {
  console.log("No local process record.");
  process.exit(0);
}
const { pid } = JSON.parse(readFileSync(file, "utf8"));
let args = "";
try {
  args = execFileSync("ps", ["-p", String(pid), "-o", "args="], {
    encoding: "utf8",
  });
} catch {}
if (args.includes(join(root, "scripts/dev.mjs"))) {
  process.kill(pid, "SIGTERM");
  for (let i = 0; i < 30; i++) {
    try {
      process.kill(pid, 0);
    } catch {
      break;
    }
    await new Promise((resolve) => setTimeout(resolve, 200));
  }
  console.log("Stopped local API and web. Database volume retained.");
} else {
  console.log(
    "Recorded process is no longer owned by this project; nothing was stopped.",
  );
}
unlinkSync(file);
