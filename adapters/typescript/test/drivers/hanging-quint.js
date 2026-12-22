#!/usr/bin/env node
// Stands in for Quint. It starts a trace and never ends. It writes its process ID to a file next to the specification.
import { openSync, readFileSync, renameSync, writeFileSync, writeSync } from "node:fs";

const args = process.argv.slice(2);
if (args[0] === "--version") {
  console.log(readFileSync(new URL("../../../../QUINT_VERSION", import.meta.url), "utf8").trim());
} else {
  const output = args.indexOf("--out-itf");
  // The file stays open, because Windows does not remove an open file.
  writeSync(openSync(args[output + 1].replace("{seq}", "0"), "w"), "{");
  const file = `${args[output - 1]}.pid`;
  writeFileSync(`${file}.new`, String(process.pid));
  renameSync(`${file}.new`, file);
  setInterval(() => {}, 60_000);
}
