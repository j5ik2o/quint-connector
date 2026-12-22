import { decodeFields } from "./codec.ts";
import { isJsonObject, JsonNumber, type JsonValue, parseJson } from "./json.ts";
import { Picks } from "./picks.ts";

export const PROTOCOL_VERSION = 1n;

/** A request of the core (`spec/sidecar-protocol.md` §3). */
export type Request =
  | { readonly op: "hello"; readonly version: bigint }
  | { readonly op: "init"; readonly traceIndex: bigint; readonly picks: Picks }
  | {
      readonly op: "step";
      readonly traceIndex: bigint;
      readonly stepIndex: bigint;
      readonly action: string;
      readonly picks: Picks;
    }
  | { readonly op: "shutdown" };

const UTF8 = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });

export function parseRequest(line: Uint8Array): Request {
  const json = parseJson(UTF8.decode(line));
  if (!isJsonObject(json)) {
    throw new Error("a request must be a JSON object");
  }
  const members = new Members(json);
  const op = members.text("op");
  const request = readRequest(op, members);
  members.expectNoMore(op);
  return request;
}

function readRequest(op: string, members: Members): Request {
  switch (op) {
    case "hello": {
      const version = members.index("protocol_version");
      // Another version can have other keys. The core must still learn which version this driver speaks.
      if (version !== PROTOCOL_VERSION) {
        members.ignoreRest();
      }
      return { op, version };
    }
    case "init":
      return { op, traceIndex: members.index("trace_index"), picks: members.picks() };
    case "step":
      return {
        op,
        traceIndex: members.index("trace_index"),
        stepIndex: members.index("step_index"),
        action: members.text("action"),
        picks: members.picks(),
      };
    case "shutdown":
      return { op };
    default:
      throw new Error(`unknown op ${JSON.stringify(op)}`);
  }
}

/** The members of a request that were not read yet. */
class Members {
  readonly #rest: Map<string, JsonValue>;

  constructor(json: ReadonlyMap<string, JsonValue>) {
    this.#rest = new Map(json);
  }

  text(key: string): string {
    const value = this.#take(key);
    if (typeof value !== "string") {
      throw new Error(`${key} must be a string`);
    }
    return value;
  }

  index(key: string): bigint {
    const value = this.#take(key);
    if (!(value instanceof JsonNumber) || !/^[0-9]+$/.test(value.text)) {
      throw new Error(`${key} must be a JSON integer that is not negative`);
    }
    return BigInt(value.text);
  }

  picks(): Picks {
    const value = this.#take("picks");
    if (!isJsonObject(value)) {
      throw new Error("picks must be an object");
    }
    return new Picks(decodeFields(value));
  }

  ignoreRest(): void {
    this.#rest.clear();
  }

  expectNoMore(op: string): void {
    for (const key of this.#rest.keys()) {
      throw new Error(`unknown key ${JSON.stringify(key)} in the request "${op}"`);
    }
  }

  #take(key: string): JsonValue {
    const value = this.#rest.get(key);
    if (value === undefined) {
      throw new Error(`the request has no key "${key}"`);
    }
    this.#rest.delete(key);
    return value;
  }
}
