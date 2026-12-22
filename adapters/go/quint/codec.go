// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"bytes"
	"errors"
	"fmt"
	"math/big"
	"regexp"
	"slices"
	"strings"
)

// decimal is the only spelling of an integer. big.Int.SetString accepts more, for example "+2", "02", and "-0".
var decimal = regexp.MustCompile(`^(?:0|-?[1-9][0-9]*)$`)

// decodeValue reads a value in the encoding of spec/itf.md §3.
func decodeValue(json any) (Value, error) {
	switch json := json.(type) {
	case bool:
		return Bool(json), nil
	case string:
		return String(json), nil
	case []any:
		items, err := decodeItems(json)
		return List(items), err
	case jsonObject:
		for key := range json {
			if strings.HasPrefix(key, "#") {
				return decodeMarked(key, json)
			}
		}
		tag, isString := json["tag"].(string)
		value, hasValue := json["value"]
		if len(json) == 2 && isString && hasValue {
			payload, err := decodeValue(value)
			return Variant{Tag: tag, Value: payload}, err
		}
		return decodeFields(json)
	case nil:
		return nil, errors.New("JSON null is not a Quint value")
	default:
		return nil, fmt.Errorf("the JSON number %v is not a Quint value", json)
	}
}

// decodeFields reads the members of an object as named values. The object is never a variant.
func decodeFields(json jsonObject) (Record, error) {
	record := make(Record, len(json))
	for name, member := range json {
		if strings.HasPrefix(name, "#") {
			return nil, fmt.Errorf("the name %q must not start with #", name)
		}
		value, err := decodeValue(member)
		if err != nil {
			return nil, fmt.Errorf("%q: %w", name, err)
		}
		record[name] = value
	}
	return record, nil
}

func decodeMarked(marker string, json jsonObject) (Value, error) {
	if len(json) != 1 {
		return nil, fmt.Errorf("a value with the key %q must have no other key", marker)
	}
	if marker == "#bigint" {
		digits, isString := json[marker].(string)
		if !isString || !decimal.MatchString(digits) {
			return nil, errors.New("#bigint must be a string with a decimal integer, without leading zeros")
		}
		value, _ := new(big.Int).SetString(digits, 10)
		return Integer{value}, nil
	}
	if marker != "#tup" && marker != "#set" && marker != "#map" {
		return nil, fmt.Errorf("unknown key %q in a value", marker)
	}
	content, isArray := json[marker].([]any)
	if !isArray {
		return nil, fmt.Errorf("%s must be an array", marker)
	}
	if marker == "#map" {
		return decodeMap(content)
	}
	items, err := decodeItems(content)
	if err != nil {
		return nil, err
	}
	if marker == "#tup" {
		return Tuple(items), nil
	}
	return checkDistinct(Set(items))
}

func decodeMap(content []any) (Value, error) {
	entries := make(Map, len(content))
	for i, item := range content {
		pair, isArray := item.([]any)
		if !isArray || len(pair) != 2 {
			return nil, errors.New("an entry of #map must be an array of a key and a value")
		}
		decoded, err := decodeItems(pair)
		if err != nil {
			return nil, err
		}
		entries[i] = Entry{Key: decoded[0], Value: decoded[1]}
	}
	return checkDistinct(entries)
}

// checkDistinct rejects a set with equal elements and a map with equal keys, as the encoder does.
func checkDistinct(value Value) (Value, error) {
	_, err := appendValue(nil, value, 0)
	return value, err
}

func decodeItems(json []any) ([]Value, error) {
	items := make([]Value, len(json))
	for i, item := range json {
		value, err := decodeValue(item)
		if err != nil {
			return nil, err
		}
		items[i] = value
	}
	return items, nil
}

// appendValue writes a value in the encoding of spec/itf.md §3. The text is canonical: two values have the same text
// exactly when they are equal. depth is the number of arrays and objects around the value.
func appendValue(out []byte, value Value, depth int) ([]byte, error) {
	switch value := value.(type) {
	case nil:
		return nil, errors.New("expected a Quint value, but got nil")
	case Bool:
		return append(out, value.String()...), nil
	case String:
		return appendString(out, string(value))
	case Integer:
		if err := checkDepth(depth); err != nil {
			return nil, err
		}
		return fmt.Appendf(out, `{"#bigint":"%s"}`, value), nil
	case List:
		return appendItems(out, value, depth)
	case Tuple:
		out, err := appendItems(append(out, `{"#tup":`...), value, depth+1)
		return append(out, '}'), err
	case Set:
		// Two arrays or objects are around each element and each entry.
		if err := checkDepth(depth + 1); err != nil {
			return nil, err
		}
		elements, err := encodeSet(value, depth+2)
		return appendMarked(out, "#set", elements), err
	case Map:
		if err := checkDepth(depth + 1); err != nil {
			return nil, err
		}
		entries, err := encodeMap(value, depth+2)
		return appendMarked(out, "#map", entries), err
	case Variant:
		if err := checkDepth(depth); err != nil {
			return nil, err
		}
		out, err := appendString(append(out, `{"tag":`...), value.Tag)
		if err != nil {
			return nil, err
		}
		out, err = appendValue(append(out, `,"value":`...), value.payload(), depth+1)
		return append(out, '}'), err
	case Record:
		if _, isString := value["tag"].(String); isString && len(value) == 2 {
			if _, ambiguous := value["value"]; ambiguous {
				return nil, errors.New(`a record must not have exactly the fields "tag", a string, and "value", ` +
					"because its encoding is that of a variant. Use quint.Variant for a sum type")
			}
		}
		return appendFields(out, value, depth)
	default:
		return nil, fmt.Errorf("expected a Quint value, but got %T", value)
	}
}

// appendFields writes the fields of a record, or the variables of a state.
func appendFields(out []byte, record Record, depth int) ([]byte, error) {
	if err := checkDepth(depth); err != nil {
		return nil, err
	}
	out = append(out, '{')
	for i, name := range sortedNames(record) {
		if strings.HasPrefix(name, "#") {
			return nil, fmt.Errorf("the name %q must not start with #", name)
		}
		if i > 0 {
			out = append(out, ',')
		}
		var err error
		if out, err = appendString(out, name); err != nil {
			return nil, err
		}
		if out, err = appendValue(append(out, ':'), record[name], depth+1); err != nil {
			return nil, fmt.Errorf("%q: %w", name, err)
		}
	}
	return append(out, '}'), nil
}

func appendItems(out []byte, items []Value, depth int) ([]byte, error) {
	if err := checkDepth(depth); err != nil {
		return nil, err
	}
	out = append(out, '[')
	for i, item := range items {
		if i > 0 {
			out = append(out, ',')
		}
		var err error
		if out, err = appendValue(out, item, depth+1); err != nil {
			return nil, err
		}
	}
	return append(out, ']'), nil
}

func appendMarked(out []byte, marker string, items [][]byte) []byte {
	out = fmt.Appendf(out, `{"%s":[`, marker)
	return append(append(out, bytes.Join(items, []byte{','})...), "]}"...)
}

// encodeSet writes the elements in a canonical order.
func encodeSet(elements Set, depth int) ([][]byte, error) {
	encodings := make([][]byte, len(elements))
	seen := make(map[string]bool, len(elements))
	for i, element := range elements {
		encoding, err := appendValue(nil, element, depth)
		if err != nil {
			return nil, err
		}
		if seen[string(encoding)] {
			return nil, fmt.Errorf("a set must not contain %s twice", element)
		}
		seen[string(encoding)] = true
		encodings[i] = encoding
	}
	slices.SortFunc(encodings, bytes.Compare)
	return encodings, nil
}

// encodeMap writes the entries in a canonical order.
func encodeMap(entries Map, depth int) ([][]byte, error) {
	encodings := make([][]byte, len(entries))
	seen := make(map[string]bool, len(entries))
	for i, entry := range entries {
		if err := checkDepth(depth); err != nil {
			return nil, err
		}
		key, err := appendValue(nil, entry.Key, depth+1)
		if err != nil {
			return nil, fmt.Errorf("a key of a map: %w", err)
		}
		if seen[string(key)] {
			return nil, fmt.Errorf("a map must not contain the key %s twice", entry.Key)
		}
		seen[string(key)] = true
		value, err := appendValue(nil, entry.Value, depth+1)
		if err != nil {
			return nil, fmt.Errorf("the value of the key %s: %w", entry.Key, err)
		}
		encodings[i] = fmt.Appendf(nil, "[%s,%s]", key, value)
	}
	slices.SortFunc(encodings, bytes.Compare)
	return encodings, nil
}

func checkDepth(depth int) error {
	if depth >= maxDepth {
		return fmt.Errorf("the value has more than %d nested arrays and objects", maxDepth)
	}
	return nil
}
