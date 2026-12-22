// Value-type specification for the conformance set.
//
// Requirements:
//   R1. `init` chooses the first `number` non-deterministically. Every
//       choice is outside the signed 64-bit range.
//   R2. Each action takes one nondet pick and updates one variable, so
//       every value type of `spec/itf.md` §3 occurs both as a pick and in
//       the state.
//   R3. Where the type has structure, the action rearranges or merges the
//       pick. A driver that echoes the encoded pick therefore fails.
//   R4. No action does arithmetic on an integer. An implementation without
//       arbitrary-precision arithmetic can keep integers as decimal strings.
//
// `spec/conformance/README.md` describes each action for driver authors.

module values {
  type Shape = Empty | Circle(int) | Rect({ width: int, height: int })

  var number: int
  var flag: bool
  var text: str
  var pair: (str, int)
  var members: Set[int]
  var labels: int -> str
  var profile: { name: str, active: bool }
  var shape: Shape
  var rows: List[List[int]]

  // The entries of `newer` win over the entries of `older`.
  pure def merge(older: int -> str, newer: int -> str): int -> str =
    older.keys().union(newer.keys()).mapBy(k =>
      if (newer.keys().contains(k)) newer.get(k) else older.get(k)
    )

  pure def rotate(s: Shape): Shape = match s {
    | Rect(r) => Rect({ width: r.height, height: r.width })
    | Circle(radius) => Circle(radius)
    | Empty => Empty
  }

  action init = {
    nondet firstNumber = Set(2^64 + 1, -(2^63) - 1).oneOf()
    all {
      number' = firstNumber,
      flag' = false,
      text' = "",
      pair' = ("", 0),
      members' = Set(),
      labels' = Map(),
      profile' = { name: "", active: false },
      shape' = Empty,
      rows' = [],
    }
  }

  action SetNumber = {
    nondet newNumber = Set(2^63, -(2^64) - 1, 10^30, -1).oneOf()
    all {
      number' = newNumber,
      flag' = flag, text' = text, pair' = pair, members' = members,
      labels' = labels, profile' = profile, shape' = shape, rows' = rows,
    }
  }

  action SetFlag = {
    nondet newFlag = Set(true, false).oneOf()
    all {
      flag' = newFlag,
      number' = number, text' = text, pair' = pair, members' = members,
      labels' = labels, profile' = profile, shape' = shape, rows' = rows,
    }
  }

  // "3" is not the integer 3. The other strings need care in JSON.
  action SetText = {
    nondet newText = Set("", "3", "a\b", "日本 😀").oneOf()
    all {
      text' = newText,
      number' = number, flag' = flag, pair' = pair, members' = members,
      labels' = labels, profile' = profile, shape' = shape, rows' = rows,
    }
  }

  action SwapPair = {
    nondet newPair = Set((1, "one"), (-2, "two")).oneOf()
    all {
      pair' = (newPair._2, newPair._1),
      number' = number, flag' = flag, text' = text, members' = members,
      labels' = labels, profile' = profile, shape' = shape, rows' = rows,
    }
  }

  action AddMembers = {
    nondet newMembers = Set(Set(), Set(1, 2), Set(2, 3)).oneOf()
    all {
      members' = members.union(newMembers),
      number' = number, flag' = flag, text' = text, pair' = pair,
      labels' = labels, profile' = profile, shape' = shape, rows' = rows,
    }
  }

  action MergeLabels = {
    nondet newLabels = Set(Map(), Map(1 -> "a", 2 -> "b"), Map(2 -> "c")).oneOf()
    all {
      labels' = merge(labels, newLabels),
      number' = number, flag' = flag, text' = text, pair' = pair,
      members' = members, profile' = profile, shape' = shape, rows' = rows,
    }
  }

  action InvertProfile = {
    nondet newProfile = Set(
      { name: "alice", active: true },
      { name: "bob", active: false }
    ).oneOf()
    all {
      profile' = { name: newProfile.name, active: not(newProfile.active) },
      number' = number, flag' = flag, text' = text, pair' = pair,
      members' = members, labels' = labels, shape' = shape, rows' = rows,
    }
  }

  action RotateShape = {
    nondet newShape = Set(Empty, Circle(3), Rect({ width: 1, height: 2 })).oneOf()
    all {
      shape' = rotate(newShape),
      number' = number, flag' = flag, text' = text, pair' = pair,
      members' = members, labels' = labels, profile' = profile, rows' = rows,
    }
  }

  // The choices have an empty list, an empty list in a list, and equal elements.
  action AppendRows = {
    nondet newRows = Set([], [[]], [[2, 1], [2, 1], [1, 1]]).oneOf()
    all {
      rows' = rows.concat(newRows),
      number' = number, flag' = flag, text' = text, pair' = pair,
      members' = members, labels' = labels, profile' = profile, shape' = shape,
    }
  }

  action step = any {
    SetNumber,
    SetFlag,
    SetText,
    SwapPair,
    AddMembers,
    MergeLabels,
    InvertProfile,
    RotateShape,
    AppendRows,
  }

  run initNumberNeedsMoreThan64BitsTest =
    init.expect(number < -(2^63) or number >= 2^63)

  run mergeTest = all {
    assert(merge(Map(1 -> "a", 2 -> "b"), Map(2 -> "c")) == Map(1 -> "a", 2 -> "c")),
    assert(merge(Map(), Map()) == Map()),
  }

  run rotateTest = all {
    assert(rotate(Rect({ width: 1, height: 2 })) == Rect({ width: 2, height: 1 })),
    assert(rotate(Circle(3)) == Circle(3)),
    assert(rotate(Empty) == Empty),
  }
}
