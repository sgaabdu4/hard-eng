// Starts the command line of React Doctor. Under Bun it waits 30 seconds for an idle worker at its end, so the start ends when the whole report is written.
import { existsSync, readFileSync } from "node:fs";

const [bun, , cli, ...args] = process.argv;
const report = args[args.indexOf("--json-out") + 1];
process.argv = [bun, cli, ...args];
// Named only now, because this file stands in another folder in each run and would be kept each time.
if (process.env.HARD_ENG_KEPT_MODULES)
  process.env.NODE_COMPILE_CACHE = process.env.HARD_ENG_KEPT_MODULES;
const isWritten = () => {
  try {
    return existsSync(report) && Boolean(JSON.parse(readFileSync(report, "utf8")));
  } catch {
    // The report is still being written.
    return false;
  }
};
setInterval(() => {
  if (isWritten()) process.exit();
}, 50);
await import(cli);
