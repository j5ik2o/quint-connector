import { isJsonArray, JsonNumber, type JsonObject, type JsonValue, MAX_DEPTH } from "./json.ts";
import {
  isList,
  QuintMap,
  type QuintRecord,
  QuintSet,
  QuintTuple,
  type QuintValue,
  QuintValueError,
  QuintVariant,
} from "./value.ts";

/** Reads a value in the encoding of `spec/itf.md` §3. */
export function decodeValue(json: JsonValue): QuintValue {
  if (typeof json === "string" || typeof json === "boolean") {
    return json;
  }
  if (json === null || json instanceof JsonNumber) {
    throw new QuintValueError(`JSON ${json === null ? "null" : `number ${json.text}`} is not a Quint value`);
  }
  if (isJsonArray(json)) {
    return Object.freeze(json.map(decodeValue));
  }
  const marker = [...json.keys()].find((key) => key.startsWith("#"));
  if (marker !== undefined) {
    return decodeMarked(marker, json);
  }
  if (json.has("tag")) {
    const tag = json.get("tag");
    const value = json.get("value");
    if (json.size !== 2 || typeof tag !== "string" || value === undefined) {
      throw new QuintValueError('a value with the key "tag" must have exactly a string "tag" and a "value"');
    }
    return new QuintVariant(tag, decodeValue(value));
  }
  return decodeFields(json);
}

/** Reads the members of an object as named values. */
export function decodeFields(json: JsonObject): QuintRecord {
  const fields: Record<string, QuintValue> = Object.create(null);
  for (const [name, value] of json) {
    if (name.startsWith("#")) {
      throw new QuintValueError(`the name ${JSON.stringify(name)} must not start with #`);
    }
    fields[name] = decodeValue(value);
  }
  return Object.freeze(fields);
}

function decodeMarked(marker: string, json: JsonObject): QuintValue {
  if (json.size !== 1) {
    throw new QuintValueError(`a value with the key "${marker}" must have no other key`);
  }
  const content = json.get(marker);
  switch (marker) {
    case "#bigint":
      return decodeInteger(content);
    case "#tup":
      return new QuintTuple(...decodeItems(marker, content).map(decodeValue));
    case "#set":
      return new QuintSet(decodeItems(marker, content).map(decodeValue));
    case "#map":
      return new QuintMap(decodeItems(marker, content).map(decodeEntry));
    default:
      throw new QuintValueError(`unknown key ${JSON.stringify(marker)} in a value`);
  }
}

// BigInt() alone accepts more spellings, for example "0x10", "02", "-0", and "".
function decodeInteger(json: JsonValue | undefined): bigint {
  if (typeof json !== "string" || !/^(?:0|-?[1-9][0-9]*)$/.test(json)) {
    throw new QuintValueError("#bigint must be a string with a decimal integer, without leading zeros");
  }
  return BigInt(json);
}

function decodeItems(marker: string, json: JsonValue | undefined): readonly JsonValue[] {
  if (json === undefined || !isJsonArray(json)) {
    throw new QuintValueError(`${marker} must be an array`);
  }
  return json;
}

function decodeEntry(json: JsonValue): readonly [QuintValue, QuintValue] {
  const [key, value, ...rest] = decodeItems("an entry of #map", json);
  if (key === undefined || value === undefined || rest.length > 0) {
    throw new QuintValueError("an entry of #map must have a key and a value");
  }
  return [decodeValue(key), decodeValue(value)];
}

/**
 * Writes the named values of a state. The caller has checked them with `snapshotFields`.
 *
 * @param depth the number of arrays and objects around the state in the message
 */
export function encodeFields(fields: QuintRecord, depth: number): string {
  const inner = deeper(depth);
  const members = Object.entries(fields).map(([name, value]) => `${JSON.stringify(name)}:${encode(value, inner)}`);
  return `{${members.join()}}`;
}

function encode(value: QuintValue, depth: number): string {
  if (typeof value === "bigint") {
    deeper(depth);
    return `{"#bigint":"${value}"}`;
  }
  if (typeof value === "boolean" || typeof value === "string") {
    return JSON.stringify(value);
  }
  if (isList(value)) {
    return encodeItems(value, depth);
  }
  if (value instanceof QuintTuple) {
    return `{"#tup":${encodeItems(value.elements, deeper(depth))}}`;
  }
  if (value instanceof QuintSet) {
    return `{"#set":${encodeItems(Array.from(value), deeper(depth))}}`;
  }
  if (value instanceof QuintMap) {
    return `{"#map":${encodeItems(Array.from(value), deeper(depth))}}`;
  }
  if (value instanceof QuintVariant) {
    return `{"tag":${JSON.stringify(value.tag)},"value":${encode(value.value, deeper(depth))}}`;
  }
  return encodeFields(value, depth);
}

function encodeItems(items: readonly QuintValue[], depth: number): string {
  const inner = deeper(depth);
  return `[${items.map((item) => encode(item, inner)).join()}]`;
}

function deeper(depth: number): number {
  if (depth >= MAX_DEPTH) {
    throw new QuintValueError(`the state has more than ${MAX_DEPTH} nested arrays and objects`);
  }
  return depth + 1;
}
