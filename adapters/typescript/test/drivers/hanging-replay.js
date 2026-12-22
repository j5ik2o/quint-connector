// A replay that never ends. The arguments are the trace and the file for the process ID of the driver.
import { nodeDriver, replayFile } from "@j5ik2o/quint-connector/testing";

const driver = nodeDriver(new URL("hanging-driver.js", import.meta.url), process.argv[3]);
await replayFile(driver, [process.argv[2]]);
