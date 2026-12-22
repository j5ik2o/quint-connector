# ITF value decoding rules

This document is the single, language-neutral definition of how
quint-connector reads Quint values from ITF (Informal Trace Format) JSON.
Every language adapter must follow these rules exactly. The conformance
test set in `spec/conformance/` is the executable check: the same spec,
the same ITF trace, and the same expected result must hold in every
language.

Source of the format: Apalache ADR-015
(https://apalache-mc.org/docs/adr/015adr-trace.html).
Observed with Quint 0.35.0 (see `QUINT_VERSION` at the repository root).

## 1. Trace file shape

An `.itf.json` file is a JSON object with these fields:

| Field | Meaning |
| ----- | ------- |
| `#meta` | Trace metadata. `format` is `"ITF"`. `source` names the `.qnt` file the trace came from. `status` is `"ok"` for a usable trace. Any other format or status is unreadable: fail, do not replay. A missing key is accepted. |
| `vars` | List of variable names in the trace. Informational only. It may contain duplicates (Quint 0.35.0 repeats the `mbt::` variables). Do NOT use it to decide which variables exist; read the states. |
| `states` | Array of states, in order. State 0 is the initial state. A trace with zero states is unreadable: fail, do not report success. |

Each state is a JSON object. Keys are variable names. The key `#meta`
holds the state metadata (`index`); it is not a Quint variable and is
never compared. The keys `mbt::actionTaken` and `mbt::nondetPicks` are
Quint's MBT metadata, not specification state, and are never compared
as state.

## 2. The `mbt::` metadata

`quint run --mbt` adds two variables to every state:

| Variable | Meaning |
| -------- | ------- |
| `mbt::actionTaken` | A JSON string naming the first named action the step executed. State 0 (the initial state) has `"init"`. |
| `mbt::nondetPicks` | A JSON object mapping each `nondet` binding name in the `init` and `step` actions to a sum-type value (see §3.6). A binding that was not used on the branch that fired is `None`. A binding that was used is `Some(value)`. Any other value is unreadable. |

Rules:

- The action to dispatch for a step is `mbt::actionTaken` of the state
  *after* the step, i.e. the action that produced that state. State 0
  is the initial state; its action is `init` and it is not dispatched
  as a step. Its picks initialise the driver instead
  (see `spec/replay-protocol.md` §3).
- Every state lists the bindings of both `init` and `step`. State 0
  has `Some` for the bindings `init` used and `None` for the bindings
  of `step`; in later states the bindings of `init` are `None`.
- If `mbt::actionTaken` is missing, empty, or not a string, the step is
  unreadable: fail, do not guess an action.
- Every key of a state that starts with `mbt::` is metadata. A key other than
  these two is ignored, and it is never compared.
- If `mbt::nondetPicks` is missing or not an object, the step is
  unreadable: fail, do not assume that there are no picks. A specification
  without `nondet` bindings has an empty object.
- If `mbt::actionTaken` names an action the driver does not know, the
  step is an unknown action: fail, do not skip it.
- `quint test` traces do NOT carry `mbt::` variables. They are not
  usable for `run`-mode replay. A trace without `mbt::actionTaken`
  is unreadable for this purpose: fail.

## 3. Quint value decoding

Every Quint value in a state is a JSON value. Decoding is total and
fail-closed: a JSON value that does not match any rule below is a
decoding error, and the trace is unreadable. Never coerce, truncate,
or silently drop a value.

Decoding is defined recursively. `decode(v)` maps a JSON value `v` to a
canonical Quint value.

### 3.1 Integers — `#bigint`

Quint integers are arbitrary-precision. A JSON number is NEVER an
integer in ITF.

- `{"#bigint": "0"}` decodes to the integer 0.
- `{"#bigint": "-2"}` decodes to the integer -2.
- `{"#bigint": "123456789012345678901234567890"}` decodes to that
  exact integer. No 64-bit (or any fixed-width) truncation is allowed.
- A JSON number such as `3` where an integer is expected is a decoding
  error. This is deliberate: JSON numbers lose precision across
  languages, and ITF requires the `#bigint` tagged object so the
  contract behaves identically in every language.
- A `#bigint` string is an optional `-` and the digits `0` to `9`, with no
  leading zeros. Zero is `"0"`. Any other string is a decoding error, for
  example `"-0"`, `"+2"`, `"02"`, and `"0_2"`. Each integer therefore has one
  spelling, and Quint writes only that one.

### 3.2 Booleans

- JSON `true` decodes to the boolean `true`.
- JSON `false` decodes to the boolean `false`.

### 3.3 Strings

- A JSON string decodes to the Quint string with the same contents.
- A string or a name with half of a surrogate pair, such as `"\ud800"`, is an
  error in both directions. UTF-8 cannot represent it.

### 3.4 Tuples — `#tup`

- `{"#tup": [v1, v2]}` decodes to the tuple `(decode(v1), decode(v2))`.
- `{"#tup": []}` decodes to the empty tuple. (It also appears as the
  payload of a `None` sum-type value; see §3.6.)
- The elements are decoded in order. The length is part of the value.
- A tuple is not a list. See §3.9.

### 3.5 Sets and maps — `#set` and `#map`

- `{"#set": [v1, v2]}` decodes to the set `{decode(v1), decode(v2)}`.
  Order in the JSON array is NOT significant. Duplicate elements after
  decoding are a decoding error (a set cannot contain a value twice).
- `{"#map": [[k1, v1], [k2, v2]]}` decodes to the map
  `{decode(k1) -> decode(v1), decode(k2) -> decode(v2)}`. Keys are
  decoded Quint values, not strings. Duplicate keys after decoding
  are a decoding error.
- An entry of `#map` is an array of exactly two values, a key and its value.
  This array is part of the `#map` form. It is not a list.
- The empty set is `{"#set": []}`. The empty map is `{"#map": []}`.

### 3.6 Sum types — `tag` / `value` records

A Quint sum type is serialised as a JSON object with exactly the keys
`tag` (a string) and `value`:

- `{"tag": "Some", "value": {"#bigint": "3"}}` decodes to
  `Some(3)`.
- `{"tag": "None", "value": {"#tup": []}}` decodes to `None`.
- In general, `{"tag": T, "value": v}` decodes to the variant `T`
  carrying `decode(v)`.
- An object with other keys, or whose `tag` is not a string, is not a
  variant. §3.7 applies to it.
- The well-known `Option` type is a sum type:
  `type Option[a] = Some(a) | None`. `Some` carries a value, `None`
  carries the empty tuple. Do not special-case `Option` in the
  decoder beyond this rule; it is an ordinary sum type.

### 3.7 Records

- A JSON object with no `#`-prefixed key that is not a variant (§3.6)
  decodes to a record. Each key is a field name; each value is decoded
  recursively. Example: `{"count": {"#bigint": "3"}}` decodes to the
  record `{count: 3}`. A state has the same form, with its own rule for
  names (see §4).
- A record can have a field named `tag`. Quint writes
  `{ tag: "a", other: 1 }` as `{"other": {"#bigint": "1"}, "tag": "a"}`.
  `core/tests/itf/tag_fields.itf.json` is a trace with such records.
- Limit: a record with exactly the fields `tag` (a string) and `value` has
  the same JSON as a variant. It decodes to a variant, and no decoder can
  tell the two apart. An encoder must reject such a record, at any depth.
  To compare it, rename one of the fields in the specification.
- A variant that lost its `value`, or that has an extra key, decodes to a
  record. A record is never equal to a variant, so a comparison with the
  variant fails. As a pick it is an error (§2). In a field outside the
  comparison scope (§4) it has no effect, like every other difference there.

### 3.8 What is NOT a value

- JSON `null` is not a Quint value. It is a decoding error wherever
  it appears.
- A JSON object with an unknown `#`-prefixed key (anything other than
  `#bigint`, `#tup`, `#set`, `#map`) is a decoding error. `#meta` belongs to
  the trace and to its states. Inside a value it is an error.
- An object with one of these four keys must have no other key. For example,
  `{"#bigint": "1", "x": true}` is a decoding error.
- A JSON object with a repeated key is an error anywhere in the document.
  Many JSON parsers keep only the last value by default.

### 3.9 Lists

Quint writes a list as a plain JSON array, with no `#` key:

| Quint | JSON |
| ----- | ---- |
| `[]` | `[]` |
| `[2, 1, 1]` | `[{"#bigint": "2"}, {"#bigint": "1"}, {"#bigint": "1"}]` |
| `[[], [true]]` | `[[], [true]]` |
| `([], 0)` | `{"#tup": [[], {"#bigint": "0"}]}` |
| `Set([], [2])` | `{"#set": [[], [{"#bigint": "2"}]]}` |
| `Map([] -> ["a"])` | `{"#map": [[[], ["a"]]]}` |
| `{ xs: [true] }` | `{"xs": [true]}` |
| `Bag([])` | `{"tag": "Bag", "value": []}` |

The form is the same in a state and in a pick. A pick of the empty list is
`{"tag": "Some", "value": []}`.

- `[v1, v2]` decodes to the list `[decode(v1), decode(v2)]`.
- The elements are decoded in order. The order and the length are part of the
  value, and an element can occur more than once.
- A list and a tuple with equal elements are different values. `[]` and
  `{"#tup": []}` are different too.
- An array directly under `#tup`, `#set`, or `#map`, and each entry of `#map`,
  belong to that form. Every other array is a list.

### 3.10 Nesting limit

- A trace file, or a message of `spec/sidecar-protocol.md`, has at most 127
  nested arrays and objects. A deeper document is an error. The count starts
  with the outermost object, so `{"a": [[]]}` has 3.
- The limit protects the stack of recursive decoders. A real trace stays far
  below it, because Quint has no recursive types.
- A value has fewer levels around it in a message than in a trace file. A
  driver can therefore read every value of a trace that the core accepts.

## 4. State decoding and comparison scope

- A state decodes to a record of Quint values, after removing the
  `#meta` key and the `mbt::` metadata keys.
- The names of variables and picks are not field names of a record. A name
  can be `tag`, but a name that starts with `#` is an error. The object that
  holds the variables or the picks is never a variant, also when its names
  are exactly `tag` and `value`.
- Comparison is by structural equality of the decoded Quint values,
  restricted to the comparison scope: the list of field names the
  specification declares comparable (see `spec/replay-protocol.md`).
  A field in the scope that is missing from either side, or from both,
  fails the replay. Fields outside the scope are not compared. The
  implementation's internal state is never compared.
- Two values that decode differently are different, even if their
  JSON spellings look similar (for example, the integer `3` as
  `#bigint` and the string `"3"` are different values).

## 5. Worked example (Quint 0.35.0, `spec/conformance/counter_0.itf.json`)

State 1 of the conformance trace:

```json
{
  "#meta": {"index": 1},
  "count": {"#bigint": "-2"},
  "mbt::actionTaken": "Decrement",
  "mbt::nondetPicks": {
    "amount": {"tag": "Some", "value": {"#bigint": "2"}}
  }
}
```

Decodes to:

- action: `Decrement`
- nondet picks: `amount = Some(2)`
- specification state: `{count: -2}`

State 0 decodes to action `init`, picks `amount = None`, state
`{count: 0}`.
