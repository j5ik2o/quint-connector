// Records with a field `tag`, next to a variant. `tag_fields.itf.json` shows
// how Quint writes them (`spec/itf.md` §3.7). Run this from the repository
// root with the version in `QUINT_VERSION`:
//
//   quint run --mbt --seed 0x51ab --max-samples 1 --max-steps 1 --n-traces 1 \
//     --verbosity 1 --out-itf core/tests/itf/tag_fields.itf.json core/tests/itf/tag_fields.qnt
//
// Without `--verbosity 1`, Quint 0.35.0 fails when it prints `tagIsNoString`.
module tag_fields {
  type Shape = Circle(int) | Empty

  var tagOnly: { tag: str }
  var tagAndOther: { tag: str, other: int }
  var tagValueAndOther: { tag: str, value: int, other: int }
  var tagIsNoString: { tag: int, value: int }
  var shape: Shape
  // The limit: this record has the JSON of the variant above.
  var ambiguous: { tag: str, value: int }
  // Variables are not fields of a record.
  var tag: str
  var value: int

  action init = all {
    tagOnly' = { tag: "Circle" },
    tagAndOther' = { tag: "Circle", other: 1 },
    tagValueAndOther' = { tag: "Circle", value: 1, other: 1 },
    tagIsNoString' = { tag: 1, value: 1 },
    shape' = Circle(1),
    ambiguous' = { tag: "Circle", value: 1 },
    tag' = "Circle",
    value' = 1,
  }

  action step = {
    nondet picked = Set({ tag: "a", other: 2 }).oneOf()
    all {
      tagOnly' = tagOnly,
      tagAndOther' = picked,
      tagValueAndOther' = tagValueAndOther,
      tagIsNoString' = tagIsNoString,
      shape' = shape,
      ambiguous' = ambiguous,
      tag' = tag,
      value' = value,
    }
  }
}
