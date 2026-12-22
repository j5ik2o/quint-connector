import { fileURLToPath } from "node:url";

/** The program of the driver and its arguments. Each element arrives as it is, also one with spaces. */
export type DriverCommand = readonly [program: string, ...args: string[]];

/**
 * Starts a driver file with the Node.js that runs the test. Node.js runs TypeScript files directly if their types can
 * be erased. For other files, for example `.tsx`, name a loader in a command of your own:
 * `[process.execPath, "--import", "tsx", "driver.tsx"]`.
 */
export function nodeDriver(file: string | URL, ...args: string[]): DriverCommand {
  return [process.execPath, file instanceof URL ? fileURLToPath(file) : file, ...args];
}

/** The command in the syntax of `--driver-cmd` (`spec/sidecar-protocol.md` §7). */
export function toCommandLine(command: DriverCommand): string {
  if (!command[0]) {
    throw new TypeError("the driver command needs a program");
  }
  return command.map(quoteArgument).join(" ");
}

// There is no escape character. Quoted parts that touch form one argument, so "..." holds everything except a double
// quote, and '"' holds that.
function quoteArgument(argument: string): string {
  return `"${argument.replaceAll('"', `"'"'"`)}"`;
}
