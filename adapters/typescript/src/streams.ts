import { closeSync, constants, openSync, writeSync } from "node:fs";
import { Socket } from "node:net";
import { setTimeout as sleep } from "node:timers/promises";

/** The two pipes to the core. */
export interface ProtocolStreams {
  readonly requests: AsyncIterable<Uint8Array>;
  writeReply(line: string): Promise<void>;
}

/**
 * Takes the standard input and output for the protocol. Then the output of the implementation goes to standard error,
 * and it reads an empty standard input.
 */
export function claimStandardStreams(): ProtocolStreams {
  const pipes = process.platform === "win32" ? undefined : movePipes();
  if (pipes !== undefined) {
    return {
      requests: new Socket({ fd: pipes.input, readable: true, writable: false }),
      writeReply: (line) => writeAll(pipes.output, line),
    };
  }
  // Only the JavaScript streams can be redirected here. The README names what this does not cover.
  const requests = process.stdin;
  process.stdout.write = process.stderr.write.bind(process.stderr) as typeof process.stdout.write;
  Object.defineProperty(process, "stdin", { value: openEmptyInput(), configurable: true });
  return { requests, writeReply: (line) => writeAll(1, line) };
}

/**
 * Moves the pipes to private descriptors, and points 0 and 1 to the null device and to standard error. This also
 * covers native code and child processes. Node has no `dup2`, but `/dev/fd` duplicates a descriptor, and a new
 * descriptor always gets the lowest free number.
 *
 * Returns `undefined`, without any change, if a stream cannot be opened again. Linux does not allow it for a socket.
 */
function movePipes(): { input: number; output: number } | undefined {
  const opened: number[] = [];
  const open = (path: string, flags: number) => {
    const descriptor = openSync(path, flags);
    opened.push(descriptor);
    return descriptor;
  };
  let input: number;
  let output: number;
  let empty: number;
  let errors: number;
  const append = constants.O_WRONLY | constants.O_APPEND;
  try {
    input = open("/dev/fd/0", constants.O_RDONLY);
    output = open("/dev/fd/1", constants.O_WRONLY);
    empty = open("/dev/null", constants.O_RDONLY);
    errors = open("/dev/fd/2", append);
  } catch {
    opened.forEach(closeSync);
    return undefined;
  }
  replace(0, `/dev/fd/${empty}`, constants.O_RDONLY);
  replace(1, `/dev/fd/${errors}`, append);
  closeSync(empty);
  closeSync(errors);
  return { input, output };
}

function replace(descriptor: number, path: string, flags: number): void {
  closeSync(descriptor);
  const actual = openSync(path, flags);
  if (actual !== descriptor) {
    throw new Error(`cannot redirect the standard streams: got descriptor ${actual} instead of ${descriptor}`);
  }
}

function openEmptyInput(): Socket {
  const input = new Socket();
  input.push(null);
  return input;
}

async function writeAll(descriptor: number, text: string): Promise<void> {
  let rest: Uint8Array = Buffer.from(text);
  while (rest.length > 0) {
    try {
      rest = rest.subarray(writeSync(descriptor, rest));
    } catch (error) {
      // The pipe can be in nonblocking mode, and the core has not read the previous part yet.
      if ((error as NodeJS.ErrnoException).code !== "EAGAIN") {
        throw error;
      }
      await sleep(1);
    }
  }
}

const LINE_FEED = 0x0a;

/** Splits the input into lines, without their line feeds. A last line without a line feed is not a request. */
export async function* readLines(input: AsyncIterable<Uint8Array>): AsyncGenerator<Uint8Array> {
  let parts: Uint8Array[] = [];
  for await (const chunk of input) {
    let start = 0;
    for (let end = chunk.indexOf(LINE_FEED); end >= 0; end = chunk.indexOf(LINE_FEED, start)) {
      parts.push(chunk.subarray(start, end));
      yield Buffer.concat(parts);
      parts = [];
      start = end + 1;
    }
    parts.push(chunk.subarray(start));
  }
}
