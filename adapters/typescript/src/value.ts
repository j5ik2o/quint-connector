import { MAX_DEPTH } from "./json.ts";

/**
 * A Quint value (`spec/itf.md` §3).
 *
 * | Quint | JavaScript |
 * | ----- | ---------- |
 * | integer | `bigint`, never `number` |
 * | boolean, string | `boolean`, `string` |
 * | list | an array |
 * | record | a plain object |
 * | tuple, set, map, variant of a sum type | {@link QuintTuple}, {@link QuintSet}, {@link QuintMap}, {@link QuintVariant} |
 */
export type QuintValue =
  bigint | boolean | string | readonly QuintValue[] | QuintRecord | QuintTuple | QuintSet | QuintMap | QuintVariant;

/**
 * A record, with one property for each field. A record that the library reads has no prototype. A record with exactly
 * the fields `tag`, a string, and `value` is an error, because its encoding is that of a {@link QuintVariant}.
 */
export type QuintRecord = { readonly [name: string]: QuintValue };

/** A value has another type than the driver expects, does not fit, or cannot exist in Quint. */
export class QuintValueError extends Error {
  override readonly name = "QuintValueError";
}

/** A tuple. It never equals a list with the same elements. */
export class QuintTuple {
  readonly elements: readonly QuintValue[];

  constructor(...elements: readonly QuintValue[]) {
    this.elements = snapshotList(elements, 0);
    Object.freeze(this);
  }
}

/**
 * A set. Its elements are compared by content, unlike those of a JavaScript `Set`. A repeated element is an error,
 * because it can hide a defect.
 */
export class QuintSet implements Iterable<QuintValue> {
  readonly #elements = new Map<string, QuintValue>();

  constructor(elements: Iterable<QuintValue> = []) {
    for (const element of elements) {
      const copy = snapshot(element, 0);
      const key = canonicalText(copy);
      if (this.#elements.has(key)) {
        throw new QuintValueError(`a set must not contain ${formatValue(copy)} twice`);
      }
      this.#elements.set(key, copy);
    }
    Object.freeze(this);
  }

  get size(): number {
    return this.#elements.size;
  }

  has(element: QuintValue): boolean {
    return this.#elements.has(canonicalText(snapshot(element, 0)));
  }

  [Symbol.iterator](): IterableIterator<QuintValue> {
    return this.#elements.values();
  }
}

/**
 * A map. Its keys are compared by content, unlike those of a JavaScript `Map`. The constructor accepts a JavaScript
 * `Map` or `[key, value]` pairs. A repeated key is an error.
 */
export class QuintMap implements Iterable<readonly [QuintValue, QuintValue]> {
  readonly #entries = new Map<string, readonly [QuintValue, QuintValue]>();

  constructor(entries: Iterable<readonly [QuintValue, QuintValue]> = []) {
    for (const [key, value] of entries) {
      const entry = Object.freeze([snapshot(key, 0), snapshot(value, 0)] as const);
      const text = canonicalText(entry[0]);
      if (this.#entries.has(text)) {
        throw new QuintValueError(`a map must not contain the key ${formatValue(entry[0])} twice`);
      }
      this.#entries.set(text, entry);
    }
    Object.freeze(this);
  }

  get size(): number {
    return this.#entries.size;
  }

  has(key: QuintValue): boolean {
    return this.#entries.has(canonicalText(snapshot(key, 0)));
  }

  /** The value of a key, or `undefined` when the map does not contain it. */
  get(key: QuintValue): QuintValue | undefined {
    return this.#entries.get(canonicalText(snapshot(key, 0)))?.[1];
  }

  [Symbol.iterator](): IterableIterator<readonly [QuintValue, QuintValue]> {
    return this.#entries.values();
  }
}

/** A variant of a sum type, for example `new QuintVariant("Circle", 3n)`. */
export class QuintVariant {
  readonly tag: string;
  readonly value: QuintValue;

  /** Without a payload, the encoding uses the empty tuple. */
  constructor(tag: string, value: QuintValue = new QuintTuple()) {
    this.tag = checkText(tag, "the tag of a variant");
    this.value = snapshot(value, 0);
    Object.freeze(this);
  }
}

// --- Reading a value. Each function fails when the value has another type, or is absent. ---

type Read = QuintValue | undefined;

/** The integer, without loss. */
export function asInteger(value: Read): bigint {
  return typeof value === "bigint" ? value : wrongType("an integer", value);
}

/** The integer as a `number`. Fails when a `number` cannot hold it exactly. */
export function asNumber(value: Read): number {
  const number = Number(asInteger(value));
  if (!Number.isSafeInteger(number)) {
    throw new QuintValueError(`the integer ${value} does not fit in a number. Read it with asInteger.`);
  }
  return number;
}

export function asBoolean(value: Read): boolean {
  return typeof value === "boolean" ? value : wrongType("a boolean", value);
}

export function asString(value: Read): string {
  return typeof value === "string" ? value : wrongType("a string", value);
}

/** The elements of the list, in order. */
export function asList(value: Read): readonly QuintValue[] {
  return isList(value) ? value : wrongType("a list", value);
}

/** The elements of the tuple, in order. */
export function asTuple(value: Read): readonly QuintValue[] {
  return value instanceof QuintTuple ? value.elements : wrongType("a tuple", value);
}

export function asSet(value: Read): QuintSet {
  return value instanceof QuintSet ? value : wrongType("a set", value);
}

export function asMap(value: Read): QuintMap {
  return value instanceof QuintMap ? value : wrongType("a map", value);
}

export function asRecord(value: Read): QuintRecord {
  return isRecord(value) ? value : wrongType("a record", value);
}

export function asVariant(value: Read): QuintVariant {
  return value instanceof QuintVariant ? value : wrongType("a variant of a sum type", value);
}

function wrongType(expected: string, value: unknown): never {
  throw new QuintValueError(`expected ${expected}, but got ${describe(value)}`);
}

function describe(value: unknown): string {
  if (typeof value === "bigint") return "an integer";
  if (typeof value === "boolean") return "a boolean";
  if (typeof value === "string") return "a string";
  if (typeof value === "number") return `the number ${value}. Integers must be bigint, for example 3n or BigInt(count)`;
  if (value === null || value === undefined) return String(value);
  if (Array.isArray(value)) return "a list";
  if (value instanceof QuintTuple) return "a tuple";
  if (value instanceof QuintSet) return "a set";
  if (value instanceof QuintMap) return "a map";
  if (value instanceof QuintVariant) return "a variant of a sum type";
  if (value instanceof Set) return "a JavaScript Set. Use new QuintSet(set)";
  if (value instanceof Map) return "a JavaScript Map. Use new QuintMap(map)";
  if (value instanceof Promise) return "a Promise. Is an await missing?";
  if (typeof value !== "object") return `a ${typeof value}`;
  return isRecord(value) ? "a record" : `an instance of ${value.constructor?.name || "a class"}`;
}

export function isList(value: unknown): value is readonly QuintValue[] {
  return Array.isArray(value);
}

/** An object of a class is not a record, because a private field would silently be missing from it. */
export function isRecord(value: unknown): value is QuintRecord {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  const prototype = Object.getPrototypeOf(value);
  return prototype === null || prototype === Object.prototype;
}

// --- Copies ---

/**
 * Checks a value that can come from JavaScript code without types, and copies the parts that the caller could change
 * later. `depth` counts the arrays and records around the value, so that a cycle ends with an error.
 */
export function snapshot(value: unknown, depth: number): QuintValue {
  if (typeof value === "bigint" || typeof value === "boolean") {
    return value;
  }
  if (typeof value === "string") {
    return checkText(value, "a string");
  }
  if (
    value instanceof QuintTuple ||
    value instanceof QuintSet ||
    value instanceof QuintMap ||
    value instanceof QuintVariant
  ) {
    return value;
  }
  if (isList(value)) {
    return snapshotList(value, depth);
  }
  if (isRecord(value)) {
    const record = snapshotFields(value, "field", depth);
    if (typeof record.tag === "string" && record.value !== undefined && Object.keys(record).length === 2) {
      throw new QuintValueError(
        'a record must not have exactly the fields "tag", a string, and "value", because its encoding is that of a ' +
          "variant. Use new QuintVariant(tag, value) for a sum type.",
      );
    }
    return record;
  }
  throw new QuintValueError(`expected a Quint value, but got ${describe(value)}`);
}

/** Copies the fields of a record, or the variables of a state. */
export function snapshotFields(record: object, what: string, depth: number): QuintRecord {
  checkDepth(depth);
  const copy: Record<string, QuintValue> = Object.create(null);
  for (const name of Reflect.ownKeys(record)) {
    if (typeof name === "symbol") {
      throw new QuintValueError(`a ${what} must have a string as its name, but got ${String(name)}`);
    }
    checkText(name, `the name of a ${what}`);
    if (name.startsWith("#")) {
      throw new QuintValueError(`a ${what} must not have the name ${JSON.stringify(name)}, because it starts with #`);
    }
    copy[name] = within(`${what} ${JSON.stringify(name)}`, () => snapshot(Reflect.get(record, name), depth + 1));
  }
  return Object.freeze(copy);
}

function snapshotList(elements: readonly unknown[], depth: number): readonly QuintValue[] {
  checkDepth(depth);
  // Array.from also visits the holes of a sparse array.
  return Object.freeze(Array.from(elements, (element) => snapshot(element, depth + 1)));
}

function checkDepth(depth: number): void {
  if (depth >= MAX_DEPTH) {
    throw new QuintValueError(`a value has more than ${MAX_DEPTH} nested levels`);
  }
}

function checkText(text: unknown, what: string): string {
  if (typeof text !== "string") {
    throw new QuintValueError(`${what} must be a string, but got ${describe(text)}`);
  }
  if (!text.isWellFormed()) {
    throw new QuintValueError(`${what} has half of a surrogate pair: ${JSON.stringify(text)}`);
  }
  return text;
}

function within<T>(place: string, action: () => T): T {
  try {
    return action();
  } catch (error) {
    throw error instanceof QuintValueError ? new QuintValueError(`${place}: ${error.message}`) : error;
  }
}

// --- Text ---

/** A text that is the same for two values exactly when the values are equal. */
export function canonicalText(value: QuintValue): string {
  if (typeof value === "bigint" || typeof value === "boolean") {
    return String(value);
  }
  if (typeof value === "string") {
    return JSON.stringify(value);
  }
  if (isList(value)) {
    return `[${value.map(canonicalText).join()}]`;
  }
  if (value instanceof QuintTuple) {
    return `(${value.elements.map(canonicalText).join()})`;
  }
  if (value instanceof QuintSet) {
    return `Set(${Array.from(value, canonicalText).sort().join()})`;
  }
  if (value instanceof QuintMap) {
    return `Map(${Array.from(value, ([key, item]) => `${canonicalText(key)}->${canonicalText(item)}`)
      .sort()
      .join()})`;
  }
  if (value instanceof QuintVariant) {
    return `<${JSON.stringify(value.tag)} ${canonicalText(value.value)}>`;
  }
  return `{${Object.entries(value)
    .map(([name, field]) => `${JSON.stringify(name)}:${canonicalText(field)}`)
    .sort()
    .join()}}`;
}

/** Writes a value for people, in the form that the core uses in its messages. */
export function formatValue(value: QuintValue): string {
  if (typeof value === "bigint" || typeof value === "boolean") {
    return String(value);
  }
  if (typeof value === "string") {
    return quote(value);
  }
  if (isList(value)) {
    return `[${value.map(formatValue).join(", ")}]`;
  }
  if (value instanceof QuintTuple) {
    return `(${value.elements.map(formatValue).join(", ")})`;
  }
  if (value instanceof QuintSet) {
    return `Set(${Array.from(value, formatValue).join(", ")})`;
  }
  if (value instanceof QuintMap) {
    return `Map(${Array.from(value, ([key, item]) => `${formatValue(key)} -> ${formatValue(item)}`).join(", ")})`;
  }
  if (value instanceof QuintVariant) {
    return `${value.tag}(${formatValue(value.value)})`;
  }
  const fields = Object.entries(value).map(([name, field]) => `${name}: ${formatValue(field)}`);
  return `{${fields.join(", ")}}`;
}

const ESCAPES: Readonly<Record<string, string>> = {
  '"': '\\"',
  "\\": "\\\\",
  "\n": "\\n",
  "\r": "\\r",
  "\t": "\\t",
  "\0": "\\0",
};

/**
 * Two texts that differ only in an invisible character, or in a mark that joins the character before it, must not look
 * the same. The first four letters in the pattern are Hangul letters without a shape. The last two are the voice marks
 * of halfwidth Katakana, which the core shows, because they have a shape of their own.
 */
export function quote(text: string): string {
  const escaped = text.replace(
    /["\\\u115f\u1160\u3164\uffa0]|(?![ \uff9e\uff9f])[\p{C}\p{Z}\p{Grapheme_Extend}]/gu,
    (character) => {
      return ESCAPES[character] ?? `\\u{${character.codePointAt(0)?.toString(16)}}`;
    },
  );
  return `"${escaped}"`;
}
