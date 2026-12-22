// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"encoding/json"
	"reflect"
	"strings"
	"testing"
)

func TestParseJSON(t *testing.T) {
	got, err := parseJSON([]byte(` {"a" : [ true, false,null, "\u0061\n\ud83d\uDE00\\ud800" ],` + "\t" + `"b": {} , "c":[-0, 1.0, 12345678901234567890123]}` + "\r\n"))
	want := jsonObject{
		"a": []any{true, false, nil, "a\n😀\\ud800"},
		"b": jsonObject{},
		"c": []any{json.Number("-0"), json.Number("1.0"), json.Number("12345678901234567890123")},
	}
	if err != nil || !reflect.DeepEqual(got, want) {
		t.Errorf("got %#v, %v", got, err)
	}
}

func TestParseJSONRejects(t *testing.T) {
	for _, document := range []string{
		"", " ", "not json", "nul", "True", "NaN", "01", "+1", "1.", ".5", "-", "1e", "{", "{}}", "{} {}", "{'a': 1}",
		"{a: 1}", `{"a" 1}`, `{"a": 1,}`, "[1,]", "[1 2]", "[", `"open`, `"\`, `"\x"`, `"\u12"`, `"\u+123"`, `"\ud800"`,
		`"\udc00\ud800"`, `"\ud800\u0041"`, `"\ud800\ud800\udc00"`, `"\ud800x"`, "\"tab\there\"", "// comment",
		"\uFEFF{}", "\u00A01", "\"\xFF\"", "\"\xC0\xAF\"", "\"\xED\xA0\x80\"", "\"\xF4\x90\x80\x80\"", "\x00",
		`{"a": 1, "a": 1}`, `{"a": 1, "\u0061": 1}`, `[{"a": {"b": 1, "b": 1}}]`,
	} {
		if got, err := parseJSON([]byte(document)); err == nil || !strings.HasPrefix(err.Error(), "malformed JSON: ") {
			t.Errorf("%q: got %v, %v", document, got, err)
		}
	}
}

func TestParseJSONLimitsTheNesting(t *testing.T) {
	for depth, ok := range map[int]bool{127: true, 128: false, 1_000_000: false} {
		_, arrays := parseJSON([]byte(strings.Repeat("[", depth) + strings.Repeat("]", depth)))
		_, objects := parseJSON([]byte(strings.Repeat(`{"a":`, depth-1) + "{}" + strings.Repeat("}", depth-1)))
		if (arrays == nil) != ok || (objects == nil) != ok {
			t.Errorf("%d levels: %v, %v", depth, arrays, objects)
		}
	}
}
