// Never answers. It writes its process ID to the file that the first argument names.
import { renameSync, writeFileSync } from "node:fs";

console.error("the driver hangs");
const file = process.argv[2];
writeFileSync(`${file}.new`, String(process.pid));
renameSync(`${file}.new`, file);
setInterval(() => {}, 60_000);
