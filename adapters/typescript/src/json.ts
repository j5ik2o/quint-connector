/**
 * A strict JSON parser. `JSON.parse` keeps only the last of two equal keys, rounds large integers, and does not tell
 * `1` from `1.0`. The protocol makes each of these an error or needs the exact text.
 */

/** A JSON number as it was written. */
export class JsonNumber {
  readonly text: string;

  constructor(text: string) {
    this.text = text;
  }
}

export type JsonObject = ReadonlyMap<string, JsonValue>;

export type JsonValue = null | boolean | string | JsonNumber | readonly JsonValue[] | JsonObject;

/** The limit of `spec/itf.md` §3.10 for nested arrays and objects in one message. */
export const MAX_DEPTH = 127;

const NUMBER = /-?(?:0|[1-9][0-9]*)(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?/y;
const WHITESPACE = /[ \t\r\n]*/y;

export function parseJson(text: string): JsonValue {
  const parser = new Parser(text);
  return parser.document();
}

export function isJsonObject(value: JsonValue): value is JsonObject {
  return value instanceof Map;
}

export function isJsonArray(value: JsonValue): value is readonly JsonValue[] {
  return Array.isArray(value);
}

class Parser {
  readonly #text: string;
  #position = 0;

  constructor(text: string) {
    this.#text = text;
  }

  document(): JsonValue {
    const value = this.#value(0);
    this.#skipWhitespace();
    if (this.#position < this.#text.length) {
      throw this.#error("unexpected text after the value");
    }
    return value;
  }

  #value(depth: number): JsonValue {
    this.#skipWhitespace();
    switch (this.#text[this.#position]) {
      case "{":
        return this.#object(this.#deeper(depth));
      case "[":
        return this.#array(this.#deeper(depth));
      case '"':
        return this.#string();
      case "t":
        return this.#literal("true", true);
      case "f":
        return this.#literal("false", false);
      case "n":
        return this.#literal("null", null);
      default:
        return this.#number();
    }
  }

  #deeper(depth: number): number {
    if (depth === MAX_DEPTH) {
      throw this.#error(`more than ${MAX_DEPTH} nested arrays and objects`);
    }
    return depth + 1;
  }

  #object(depth: number): JsonObject {
    const members = new Map<string, JsonValue>();
    this.#position++;
    if (this.#accept("}")) {
      return members;
    }
    do {
      this.#skipWhitespace();
      if (this.#text[this.#position] !== '"') {
        throw this.#error("expected a key");
      }
      const key = this.#string();
      if (members.has(key)) {
        throw this.#error(`the key ${JSON.stringify(key)} occurs twice`);
      }
      this.#expect(":");
      members.set(key, this.#value(depth));
    } while (this.#accept(","));
    this.#expect("}");
    return members;
  }

  #array(depth: number): readonly JsonValue[] {
    const items: JsonValue[] = [];
    this.#position++;
    if (this.#accept("]")) {
      return items;
    }
    do {
      items.push(this.#value(depth));
    } while (this.#accept(","));
    this.#expect("]");
    return items;
  }

  #string(): string {
    let end = this.#position + 1;
    while (this.#text[end] !== '"') {
      if (end >= this.#text.length) {
        throw this.#error("a string does not end");
      }
      end += this.#text[end] === "\\" ? 2 : 1;
    }
    let value: string;
    try {
      value = JSON.parse(this.#text.slice(this.#position, end + 1));
    } catch {
      throw this.#error("a string has a wrong escape or a control character");
    }
    if (!value.isWellFormed()) {
      throw this.#error("a string has half of a surrogate pair");
    }
    this.#position = end + 1;
    return value;
  }

  #number(): JsonNumber {
    NUMBER.lastIndex = this.#position;
    const text = NUMBER.exec(this.#text)?.[0];
    if (text === undefined) {
      throw this.#error("expected a value");
    }
    this.#position += text.length;
    return new JsonNumber(text);
  }

  #literal<T extends JsonValue>(word: string, value: T): T {
    if (!this.#text.startsWith(word, this.#position)) {
      throw this.#error("expected a value");
    }
    this.#position += word.length;
    return value;
  }

  #skipWhitespace(): void {
    WHITESPACE.lastIndex = this.#position;
    WHITESPACE.exec(this.#text);
    this.#position = WHITESPACE.lastIndex;
  }

  #accept(character: string): boolean {
    this.#skipWhitespace();
    if (this.#text[this.#position] !== character) {
      return false;
    }
    this.#position++;
    return true;
  }

  #expect(character: string): void {
    if (!this.#accept(character)) {
      throw this.#error(`expected "${character}"`);
    }
  }

  #error(what: string): Error {
    return new SyntaxError(`malformed JSON at position ${this.#position}: ${what}`);
  }
}
