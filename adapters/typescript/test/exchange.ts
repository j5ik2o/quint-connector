import { spawn } from "node:child_process";
import { once } from "node:events";
import { text } from "node:stream/consumers";

/** Starts a driver, writes all the lines at once, and closes the input. */
export async function exchange(driver: string, lines: readonly string[], end = "\n") {
  const child = spawn(process.execPath, [driver], { stdio: ["pipe", "pipe", "pipe"] });
  child.stdin.end(lines.join("\n") + end);
  const [output, errors, [exitCode]] = await Promise.all([
    text(child.stdout),
    text(child.stderr),
    once(child, "exit") as Promise<[number | null]>,
  ]);
  const replies: unknown[] = output
    .split("\n")
    .slice(0, -1)
    .map((line) => JSON.parse(line));
  return { replies, errors, exitCode };
}
