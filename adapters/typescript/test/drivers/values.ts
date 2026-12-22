/** The implementation of the `values` suite (`spec/conformance/README.md`). It does not know Quint. */

export type Shape =
  | { readonly kind: "empty" }
  | { readonly kind: "circle"; readonly radius: bigint }
  | { readonly kind: "rect"; readonly width: bigint; readonly height: bigint };

export interface Profile {
  readonly name: string;
  readonly active: boolean;
}

export class Values {
  number: bigint;
  flag = false;
  text = "";
  pair: readonly [name: string, number: bigint] = ["", 0n];
  readonly members = new Set<bigint>();
  readonly labels = new Map<bigint, string>();
  profile: Profile = { name: "", active: false };
  shape: Shape = { kind: "empty" };
  readonly rows: (readonly bigint[])[] = [];

  constructor(firstNumber: bigint) {
    this.number = firstNumber;
  }

  swapPair(number: bigint, name: string): void {
    this.pair = [name, number];
  }

  addMembers(members: Iterable<bigint>): void {
    for (const member of members) {
      this.members.add(member);
    }
  }

  mergeLabels(labels: Iterable<readonly [bigint, string]>): void {
    for (const [key, label] of labels) {
      this.labels.set(key, label);
    }
  }

  invertProfile({ name, active }: Profile): void {
    this.profile = { name, active: !active };
  }

  rotateShape(shape: Shape): void {
    this.shape = shape.kind === "rect" ? { kind: "rect", width: shape.height, height: shape.width } : shape;
  }

  appendRows(rows: Iterable<readonly bigint[]>): void {
    this.rows.push(...rows);
  }
}
