// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"strconv"
	"unicode/utf16"
	"unicode/utf8"
)

// maxDepth is the limit for nested arrays and objects in a message (spec/itf.md §3.10).
const maxDepth = 127

type jsonObject = map[string]any

// parseJSON reads one JSON document into nil, bool, string, json.Number, []any, and jsonObject.
//
// encoding/json accepts a repeated key, replaces invalid UTF-8 and half of a surrogate pair, and allows a deeper
// nesting. Here these are errors, because each of them can hide a damaged value.
func parseJSON(document []byte) (any, error) {
	if !utf8.Valid(document) {
		return nil, errors.New("malformed JSON: not valid UTF-8")
	}
	var syntax json.RawMessage
	if err := json.Unmarshal(document, &syntax); err != nil {
		return nil, fmt.Errorf("malformed JSON: %w", err)
	}
	if hasHalfSurrogatePair(document) {
		return nil, errors.New("malformed JSON: a string has half of a surrogate pair")
	}
	decoder := json.NewDecoder(bytes.NewReader(document))
	decoder.UseNumber()
	value, err := readJSON(decoder, 0)
	if err != nil {
		return nil, fmt.Errorf("malformed JSON: %w", err)
	}
	return value, nil
}

func readJSON(decoder *json.Decoder, depth int) (any, error) {
	token, err := decoder.Token()
	if err != nil {
		return nil, err
	}
	start, nested := token.(json.Delim)
	if !nested {
		return token, nil
	}
	if depth == maxDepth {
		return nil, fmt.Errorf("more than %d nested arrays and objects", maxDepth)
	}
	object, items := jsonObject{}, []any{}
	for decoder.More() {
		var key string
		if start == '{' {
			token, err := decoder.Token()
			if err != nil {
				return nil, err
			}
			key = token.(string)
			if _, repeated := object[key]; repeated {
				return nil, fmt.Errorf("the key %q occurs twice", key)
			}
		}
		value, err := readJSON(decoder, depth+1)
		if err != nil {
			return nil, err
		}
		if start == '{' {
			object[key] = value
		} else {
			items = append(items, value)
		}
	}
	if _, err := decoder.Token(); err != nil {
		return nil, err
	}
	if start == '{' {
		return object, nil
	}
	return items, nil
}

// hasHalfSurrogatePair looks at the \u escapes of a valid JSON document. A backslash occurs only in a string.
func hasHalfSurrogatePair(document []byte) bool {
	for i := 0; i < len(document); i++ {
		if document[i] != '\\' {
			continue
		}
		unit, ok := escapedUnit(document[i:])
		if !ok {
			i++
			continue
		}
		i += 5
		if !utf16.IsSurrogate(unit) {
			continue
		}
		next, _ := escapedUnit(document[i+1:])
		if utf16.DecodeRune(unit, next) == utf8.RuneError {
			return true
		}
		i += 6
	}
	return false
}

func escapedUnit(text []byte) (rune, bool) {
	if len(text) < 6 || text[0] != '\\' || text[1] != 'u' {
		return 0, false
	}
	unit, err := strconv.ParseUint(string(text[2:6]), 16, 16)
	return rune(unit), err == nil
}

// appendString writes a JSON string. Unlike encoding/json, it rejects invalid UTF-8.
func appendString(out []byte, text string) ([]byte, error) {
	if !utf8.ValidString(text) {
		return nil, fmt.Errorf("the text %q is not valid UTF-8", text)
	}
	out = append(out, '"')
	for i := 0; i < len(text); i++ {
		switch c := text[i]; {
		case c == '"' || c == '\\':
			out = append(out, '\\', c)
		case c < 0x20:
			out = fmt.Appendf(out, `\u%04x`, c)
		default:
			out = append(out, c)
		}
	}
	return append(out, '"'), nil
}
