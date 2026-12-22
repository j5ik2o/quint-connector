import {
  asBoolean,
  asInteger,
  asList,
  asMap,
  asRecord,
  asSet,
  asString,
  asTuple,
  asVariant,
  type Driver,
  type Picks,
  QuintMap,
  QuintSet,
  QuintTuple,
  type QuintValue,
  QuintVariant,
  runDriver,
} from "@j5ik2o/quint-connector";
import { type Shape, Values } from "./values.ts";

class ValuesDriver implements Driver {
  readonly #values: Values;

  constructor(values: Values) {
    this.#values = values;
  }

  step(action: string, picks: Picks): void {
    const values = this.#values;
    switch (action) {
      case "SetNumber":
        values.number = asInteger(picks.get("newNumber"));
        break;
      case "SetFlag":
        values.flag = asBoolean(picks.get("newFlag"));
        break;
      case "SetText":
        values.text = asString(picks.get("newText"));
        break;
      case "SwapPair": {
        const [number, name] = asTuple(picks.get("newPair"));
        values.swapPair(asInteger(number), asString(name));
        break;
      }
      case "AddMembers":
        values.addMembers(Array.from(asSet(picks.get("newMembers")), asInteger));
        break;
      case "MergeLabels":
        values.mergeLabels(
          Array.from(asMap(picks.get("newLabels")), ([key, label]) => [asInteger(key), asString(label)] as const),
        );
        break;
      case "InvertProfile": {
        const { name, active } = asRecord(picks.get("newProfile"));
        values.invertProfile({ name: asString(name), active: asBoolean(active) });
        break;
      }
      case "RotateShape":
        values.rotateShape(readShape(picks.get("newShape")));
        break;
      case "AppendRows":
        values.appendRows(asList(picks.get("newRows")).map((row) => asList(row).map(asInteger)));
        break;
      default:
        throw new Error(`no handler for the action ${action}`);
    }
  }

  project() {
    const { number, flag, text, pair, members, labels, profile, shape, rows } = this.#values;
    return {
      number,
      flag,
      text,
      pair: new QuintTuple(...pair),
      members: new QuintSet(members),
      labels: new QuintMap(labels),
      profile: { name: profile.name, active: profile.active },
      shape: writeShape(shape),
      rows,
    };
  }
}

function readShape(value: QuintValue): Shape {
  const shape = asVariant(value);
  switch (shape.tag) {
    case "Empty":
      return { kind: "empty" };
    case "Circle":
      return { kind: "circle", radius: asInteger(shape.value) };
    case "Rect": {
      const { width, height } = asRecord(shape.value);
      return { kind: "rect", width: asInteger(width), height: asInteger(height) };
    }
    default:
      throw new Error(`unknown shape ${shape.tag}`);
  }
}

function writeShape(shape: Shape): QuintVariant {
  switch (shape.kind) {
    case "empty":
      return new QuintVariant("Empty");
    case "circle":
      return new QuintVariant("Circle", shape.radius);
    case "rect":
      return new QuintVariant("Rect", { width: shape.width, height: shape.height });
  }
}

const broken = process.argv.includes("--broken");

await runDriver(
  {
    compareFields: ["number", "flag", "text", "pair", "members", "labels", "profile", "shape", "rows"],
    knownActions: [
      "SetNumber",
      "SetFlag",
      "SetText",
      "SwapPair",
      "AddMembers",
      "MergeLabels",
      "InvertProfile",
      "RotateShape",
      "AppendRows",
    ],
  },
  (picks) => new ValuesDriver(new Values(broken ? 0n : asInteger(picks.get("firstNumber")))),
);
