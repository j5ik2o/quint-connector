import { spawn, spawnSync } from "node:child_process";
import { readFileSync, writeSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";
import { type Driver, runDriver } from "@j5ik2o/quint-connector";

/** Counts its steps, and misbehaves in the way that the first argument names. */
const behaviour = process.argv[2] ?? "";

class SpecialDriver implements Driver {
  #count = 0n;

  async step(): Promise<void> {
    await sleep(1);
    this.#count++;
    await misbehave();
  }

  async project() {
    await sleep(1);
    return { count: this.#count };
  }

  async dispose(): Promise<void> {
    if (behaviour === "fail-in-dispose") {
      throw new Error("cannot release");
    }
    if (behaviour === "throw-and-hang-in-dispose") {
      setInterval(() => {}, 1000);
      await new Promise(() => {});
    }
  }
}

async function misbehave(): Promise<void> {
  switch (behaviour) {
    case "write-with-javascript":
      console.log("noise from console");
      process.stdout.write("noise from a stream\n");
      for await (const chunk of process.stdin) {
        throw new Error(`the implementation got a request: ${chunk}`);
      }
      break;
    case "write-around-javascript":
      writeSync(1, "noise from a descriptor\n");
      if (readFileSync(0).length > 0) {
        throw new Error("the implementation got a request");
      }
      spawnSync("/bin/sh", ["-c", "cat; echo noise from a child"], { stdio: "inherit" });
      break;
    case "leave-work-running":
      setInterval(() => {}, 1000);
      spawn(process.execPath, ["-e", "setTimeout(() => {}, 5000)"], { stdio: "inherit" });
      break;
    case "throw":
    case "throw-and-hang-in-dispose":
      throw new Error("a reason");
    case "reject-in-background":
      void Promise.reject(new Error("nobody waits"));
      break;
    case "never-finish":
      await new Promise(() => {});
      break;
    case "exit":
      process.exit(0);
  }
}

if (behaviour === "write-before") {
  console.log("noise before runDriver");
}

await runDriver({ compareFields: ["count"], knownActions: ["Step"] }, () => new SpecialDriver());
