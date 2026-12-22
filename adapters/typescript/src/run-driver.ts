import type { DriverConfig, InitDriver } from "./driver.ts";
import { Session } from "./session.ts";
import { claimStandardStreams, type ProtocolStreams, readLines } from "./streams.ts";

/**
 * Answers the requests of the core and then exits the process. Call it once, at the start of the driver program. From
 * this call on, standard output goes to standard error, and standard input is empty.
 */
export async function runDriver(config: DriverConfig, init: InitDriver): Promise<never> {
  let exitCode = 1;
  const session = new Session(config, init, log);
  try {
    exitCode = await serve(claimStandardStreams(), session);
  } catch (error) {
    log(error);
  }
  // Without a shutdown request, a trace can still be open.
  await session.abandon();
  // On some platforms, standard error is asynchronous. A timer or a server of the implementation would keep the
  // process alive, so it must not end on its own.
  await new Promise((resolve) => process.stderr.write("", resolve));
  process.exit(exitCode);
}

async function serve(streams: ProtocolStreams, session: Session): Promise<number> {
  for await (const line of readLines(streams.requests)) {
    const reply = await session.answer(line);
    await streams.writeReply(`${reply.line}\n`);
    if (reply.exitCode !== undefined) {
      return reply.exitCode;
    }
    if (reply.failed) {
      await session.abandon();
    }
  }
  log(new Error("standard input ended without a shutdown request"));
  return 1;
}

function log(error: unknown): void {
  console.error("quint-connector:", error);
}
