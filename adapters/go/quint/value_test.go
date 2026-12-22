// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"math"
	"math/big"
	"strings"
	"testing"
)

// encodeVariable writes a value as the driver does: in a state, in a message.
func encodeVariable(value Value) (string, error) {
	out, err := appendFields(nil, Record{"x": value}, 1)
	if err != nil {
		return "", err
	}
	return strings.TrimSuffix(strings.TrimPrefix(string(out), `{"x":`), "}"), nil
}

func power(exponent uint) *big.Int { return new(big.Int).Lsh(big.NewInt(1), exponent) }

func TestValuesRoundTrip(t *testing.T) {
	for encoded, value := range map[string]Value{
		`{"#bigint":"0"}`:                     Integer{},
		`{"#bigint":"-2"}`:                    Int(-2),
		`{"#bigint":"-18446744073709551616"}`: BigInt(new(big.Int).Neg(power(64))),
		`true`:                                Bool(true),
		`false`:                               Bool(false),
		`"3"`:                                 String("3"),
		`"日本 😀 \"\\\u0000\u001f<&>` + "\u2028" + `"`: String("日本 😀 \"\\\x00\x1f<&>\u2028"),
		`[]`:                                     List(nil),
		`[[],[{"#bigint":"1"},{"#bigint":"1"}]]`: List{List{}, List{Int(1), Int(1)}},
		`{"#tup":[]}`:                            Tuple{},
		`{"#tup":[[],{"#bigint":"0"}]}`:          Tuple{List{}, Int(0)},
		`{"#set":[]}`:                            Set{},
		`{"#set":[[true],{"#tup":[true]}]}`:      Set{Tuple{Bool(true)}, List{Bool(true)}},
		`{"#map":[]}`:                            Map{},
		`{"#map":[["k",false],[[],["a"]]]}`:      Map{{List{}, List{String("a")}}, {String("k"), Bool(false)}},
		`{}`:                                     Record{},
		`{"tag":"None","value":{"#tup":[]}}`:     Variant{Tag: "None"},
		`{"tag":"Bag","value":[]}`:               Variant{Tag: "Bag", Value: List{}},
		`{"name":"x","value":{}}`:                Record{"name": String("x"), "value": Record{}},
		`{"other":{"#bigint":"1"},"tag":"a"}`:    Record{"other": Int(1), "tag": String("a")},
		`{"tag":"A"}`:                            Record{"tag": String("A")},
		`{"tag":true,"value":true}`:              Record{"tag": Bool(true), "value": Bool(true)},
		`{"tag":"A","value":true,"x":true}`:      Record{"tag": String("A"), "value": Bool(true), "x": Bool(true)},
		`{"a":{"#set":[{"#map":[[{"#set":["a","b"]},{}]]}]}}`: Record{"a": Set{Map{{Set{String("b"), String("a")}, Record{}}}}},
	} {
		got, err := encodeVariable(value)
		if err != nil || got != encoded {
			t.Errorf("%v: got %s, %v, want %s", value, got, err, encoded)
		}
		decoded, err := Decode([]byte(encoded))
		if err != nil || !Equal(decoded, value) {
			t.Errorf("%s: got %v, %v", encoded, decoded, err)
		}
	}
}

func TestWrongEncodingsAreRejected(t *testing.T) {
	for _, encoded := range []string{
		`null`, `3`, `[3]`, `[null]`, `{"#bigint":3}`, `{"#bigint":""}`, `{"#bigint":"-"}`, `{"#bigint":"-0"}`,
		`{"#bigint":"+2"}`, `{"#bigint":"02"}`, `{"#bigint":"-02"}`, `{"#bigint":"0x10"}`, `{"#bigint":"0_2"}`,
		`{"#bigint":" 1"}`, `{"#bigint":"1\n"}`, `{"#bigint":"1.0"}`, `{"#bigint":"١"}`, `{"#bigint":"1","x":true}`,
		`{"#tup":{}}`, `{"#tup":[null]}`, `{"#set":true}`, `{"#set":[1]}`, `{"#set":[true,true]}`, `{"#set":[[],[]]}`,
		`{"#set":[{"#set":["a","b"]},{"#set":["b","a"]}]}`,
		`{"#set":[{"#map":[["a",true],["b",true]]},{"#map":[["b",true],["a",true]]}]}`,
		`{"#set":[{"a":true,"b":true},{"b":true,"a":true}]}`,
		`{"#map":[[]]}`, `{"#map":[["a"]]}`, `{"#map":[["a",true,true]]}`, `{"#map":["ab"]}`, `{"#map":{"a":true}}`,
		`{"#map":[["a",true],["a",false]]}`, `{"#map":[["a",null]]}`, `{"#meta":{}}`, `{"#unserializable":"x"}`,
		`{"x":true,"#y":true}`, `{"#x":true,"tag":"A"}`, `{"a":null}`, `{"tag":"A","value":null}`, `{"tag":3,"value":true}`,
	} {
		if got, err := Decode([]byte(encoded)); err == nil {
			t.Errorf("%s: got %v", encoded, got)
		}
	}
}

func TestValuesThatQuintCannotHave(t *testing.T) {
	cycle := List{nil}
	cycle[0] = cycle
	for _, test := range []struct {
		value  Value
		reason string
	}{
		{nil, "nil"},
		{String("\xff"), "UTF-8"},
		{Record{"\xff": Bool(true)}, "UTF-8"},
		{Variant{Tag: "\xff"}, "UTF-8"},
		{Record{"tag": String("A"), "value": Int(1)}, "quint.Variant"},
		{Record{"tag": String("A"), "value": nil}, "quint.Variant"},
		{Record{"#x": Bool(true)}, "start with #"},
		{Record{"age": nil}, `"age": expected a Quint value`},
		{Set{Int(1), BigInt(big.NewInt(1))}, "1 twice"},
		{Map{{String("k"), Int(1)}, {String("k"), Int(2)}}, `the key "k" twice`},
		{Map{{Key: String("k")}}, "nil"},
		{Map{{Value: String("k")}}, "nil"},
		{cycle, "127"},
	} {
		for _, value := range []Value{test.value, List{test.value}, Tuple{test.value}, Set{test.value}, Map{{test.value, Int(1)}}} {
			if got, err := encodeVariable(value); err == nil || !strings.Contains(err.Error(), test.reason) {
				t.Errorf("want an error with %q, got %q, %v", test.reason, got, err)
			}
			if Equal(value, value) {
				t.Errorf("a value with the error %q must not equal itself", test.reason)
			}
		}
	}
}

func TestTheStateLimitsTheNesting(t *testing.T) {
	// The message and the state are around the value.
	for name, test := range map[string]struct {
		wrap   func(Value) Value
		levels int
	}{
		"lists":    {func(v Value) Value { return List{v} }, 1},
		"records":  {func(v Value) Value { return Record{"a": v} }, 1},
		"variants": {func(v Value) Value { return Variant{Tag: "A", Value: v} }, 1},
		"tuples":   {func(v Value) Value { return Tuple{v} }, 2},
		"sets":     {func(v Value) Value { return Set{v} }, 2},
		"keys":     {func(v Value) Value { return Map{{v, Bool(true)}} }, 3},
		"values":   {func(v Value) Value { return Map{{Bool(true), v}} }, 3},
	} {
		for _, inner := range []struct {
			value  Value
			levels int
		}{{Bool(true), 0}, {Int(1), 1}, {List{}, 1}, {Record{}, 1}, {Tuple{}, 2}, {Set{}, 2}, {Map{}, 2}} {
			value, levels := inner.value, inner.levels
			for ; levels+test.levels <= maxDepth-2; levels += test.levels {
				value = test.wrap(value)
			}
			got, err := encodeVariable(value)
			if err != nil {
				t.Errorf("%s: %d levels: %v", name, levels, err)
			} else if _, err := parseJSON([]byte(`{"state":{"x":` + got + "}}")); err != nil {
				t.Errorf("%s: %d levels: %v", name, levels, err)
			}
			if _, err := encodeVariable(test.wrap(value)); err == nil {
				t.Errorf("%s: %d levels must be too many", name, levels+test.levels)
			}
		}
	}
}

func TestDifferentValuesAreNotEqual(t *testing.T) {
	values := []Value{
		List{String("a,b")}, List{String("a"), String("b")}, List{String("b"), String("a")}, Tuple{String("a"), String("b")},
		Set{String("a"), String("b")}, String("1"), Int(1), String("true"), Bool(true), List{}, Tuple{}, Set{}, Map{}, Record{},
		Variant{Tag: "a"}, Variant{Tag: "a", Value: List{}}, Record{"tag": String("a")},
	}
	for i, a := range values {
		for j, b := range values {
			if Equal(a, b) != (i == j) {
				t.Errorf("Equal(%v, %v) = %v", a, b, i != j)
			}
		}
	}
	if !Equal(Set{Int(1), Int(2)}, Set{Int(2), Int(1)}) {
		t.Error("the order in a set must have no meaning")
	}
}

func TestIntegersNeverLoseDigits(t *testing.T) {
	if got := Int(uint64(math.MaxUint64)).String(); got != "18446744073709551615" {
		t.Errorf("got %s", got)
	}
	if got := Int(int64(math.MinInt64)).Int64(); got != math.MinInt64 {
		t.Errorf("got %d", got)
	}
	if got := Int(int8(-3)).Int(); got != -3 {
		t.Errorf("got %d", got)
	}
	for name, convert := range map[string]func(){
		"Int64": func() { BigInt(power(63)).Int64() },
		"Int":   func() { BigInt(power(64)).Int() },
		"nil":   func() { BigInt(nil) },
	} {
		func() {
			defer func() {
				if recover() == nil {
					t.Errorf("%s: no panic", name)
				}
			}()
			convert()
		}()
	}
	// Neither side can change the value of the other.
	source := big.NewInt(1)
	value := BigInt(source)
	source.SetInt64(2)
	value.BigInt().SetInt64(3)
	if value.Int() != 1 {
		t.Errorf("got %v", value)
	}
}

func TestTheTextIsThatOfTheProgram(t *testing.T) {
	value := Record{
		"b": Set{Tuple{String("x\"\\\n\x00\u200b\u00a0é"), Variant{Tag: "None"}}},
		"a": Map{{Int(1), List{Bool(true), Bool(false)}}},
	}
	want := `{a: Map(1 -> [true, false]), b: Set(("x\"\\\n\0\u{200b}\u{a0}é", None(())))}`
	if got := value.String(); got != want {
		t.Errorf("got %s, want %s", got, want)
	}
}

func TestTheTextShowsWhatJoinsTheCharacterBeforeIt(t *testing.T) {
	value := String("\u00e9 e\u0301 \u2764\ufe0f a\u20dd \u0bc6\u0bbe \u3164")
	want := "\"\u00e9 e\\u{301} \u2764\\u{fe0f} a\\u{20dd} \u0bc6\\u{bbe} \\u{3164}\""
	if got := value.String(); got != want {
		t.Errorf("got %s, want %s", got, want)
	}
}
