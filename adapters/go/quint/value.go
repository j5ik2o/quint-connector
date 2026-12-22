// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"bytes"
	"fmt"
	"math/big"
	"slices"
	"strings"
	"unicode"
)

// Value is a value of the Quint language: an [Integer], [Bool], [String], [List], [Tuple], [Set], [Map], [Record], or
// [Variant]. Read one with a type assertion, for example value.(quint.Record). Its String method writes the value as
// the quint-connector program does in its messages.
type Value interface {
	fmt.Stringer
	quintValue()
}

// Integer is an integer without a size limit. Create one with [Int] or [BigInt]. The zero value is 0. Compare integers
// with [Equal], not with ==.
type Integer struct {
	value *big.Int
}

// Bool is a boolean.
type Bool bool

// String is a string. It must be valid UTF-8.
type String string

// List is a list. It never equals a tuple with the same elements.
type List []Value

// Tuple is a tuple.
type Tuple []Value

// Set is a set, in any order. An element that occurs twice is an error when the driver answers.
type Set []Value

// Map is a map, in any order. A key that occurs twice is an error when the driver answers.
type Map []Entry

// Entry is a key of a [Map] and its value.
type Entry struct {
	Key, Value Value
}

// Record is a record, with its fields by name. A record with exactly the fields "tag", a [String], and "value" is an
// error, because it has the same encoding as a [Variant].
type Record map[string]Value

// Variant is a variant of a sum type. A nil Value stands for a variant without a payload.
type Variant struct {
	Tag   string
	Value Value
}

func (Integer) quintValue() {}
func (Bool) quintValue()    {}
func (String) quintValue()  {}
func (List) quintValue()    {}
func (Tuple) quintValue()   {}
func (Set) quintValue()     {}
func (Map) quintValue()     {}
func (Record) quintValue()  {}
func (Variant) quintValue() {}

// Int converts any Go integer.
func Int[T ~int | ~int8 | ~int16 | ~int32 | ~int64 | ~uint | ~uint8 | ~uint16 | ~uint32 | ~uint64 | ~uintptr](n T) Integer {
	if n < 0 {
		return Integer{big.NewInt(int64(n))}
	}
	return Integer{new(big.Int).SetUint64(uint64(n))}
}

// BigInt copies n. It panics if n is nil.
func BigInt(n *big.Int) Integer {
	if n == nil {
		panic("quint: BigInt of a nil *big.Int")
	}
	return Integer{new(big.Int).Set(n)}
}

// BigInt returns the integer, without loss. The caller can change the result.
func (n Integer) BigInt() *big.Int {
	if n.value == nil {
		return new(big.Int)
	}
	return new(big.Int).Set(n.value)
}

// Int64 returns the integer as an int64. It panics if the integer does not fit.
func (n Integer) Int64() int64 {
	value := n.BigInt()
	if !value.IsInt64() {
		panic(fmt.Sprintf("the integer %s does not fit in an int64", value))
	}
	return value.Int64()
}

// Int returns the integer as an int. It panics if the integer does not fit.
func (n Integer) Int() int {
	value := n.Int64()
	if int64(int(value)) != value {
		panic(fmt.Sprintf("the integer %d does not fit in an int", value))
	}
	return int(value)
}

// Equal reports whether two values are the same Quint value. The order in a [Set] and in a [Map] has no meaning.
// A value that Quint cannot have, such as nil, equals nothing.
func Equal(a, b Value) bool {
	// The encoding is canonical.
	first, err := appendValue(nil, a, 0)
	if err != nil {
		return false
	}
	second, err := appendValue(nil, b, 0)
	return err == nil && bytes.Equal(first, second)
}

func (n Integer) String() string { return n.BigInt().String() }

func (b Bool) String() string {
	if b {
		return "true"
	}
	return "false"
}

func (s String) String() string { return quote(string(s)) }
func (l List) String() string   { return "[" + join(l) + "]" }
func (t Tuple) String() string  { return "(" + join(t) + ")" }
func (s Set) String() string    { return "Set(" + join(s) + ")" }

func (m Map) String() string {
	entries := make([]string, len(m))
	for i, entry := range m {
		entries[i] = text(entry.Key) + " -> " + text(entry.Value)
	}
	return "Map(" + strings.Join(entries, ", ") + ")"
}

func (r Record) String() string {
	fields := make([]string, 0, len(r))
	for _, name := range sortedNames(r) {
		fields = append(fields, name+": "+text(r[name]))
	}
	return "{" + strings.Join(fields, ", ") + "}"
}

func (v Variant) String() string { return v.Tag + "(" + text(v.payload()) + ")" }

func (v Variant) payload() Value {
	if v.Value == nil {
		return Tuple{}
	}
	return v.Value
}

func join(values []Value) string {
	texts := make([]string, len(values))
	for i, value := range values {
		texts[i] = text(value)
	}
	return strings.Join(texts, ", ")
}

func text(value Value) string {
	if value == nil {
		return "nil"
	}
	return value.String()
}

func sortedNames(record Record) []string {
	names := make([]string, 0, len(record))
	for name := range record {
		names = append(names, name)
	}
	slices.Sort(names)
	return names
}

// quote escapes a text like the core. %q has other escapes.
func quote(text string) string {
	var out strings.Builder
	out.WriteByte('"')
	for _, r := range text {
		switch r {
		case '"', '\\':
			out.WriteByte('\\')
			out.WriteRune(r)
		case '\n':
			out.WriteString(`\n`)
		case '\r':
			out.WriteString(`\r`)
		case '\t':
			out.WriteString(`\t`)
		case 0:
			out.WriteString(`\0`)
		default:
			if isVisible(r) {
				out.WriteRune(r)
			} else {
				fmt.Fprintf(&out, `\u{%x}`, r)
			}
		}
	}
	out.WriteByte('"')
	return out.String()
}

// isVisible is false for an invisible character and for a mark that joins the character before it. Two texts that
// differ only in such a character must not look the same.
func isVisible(r rune) bool {
	switch r {
	case '\u115f', '\u1160', '\u3164', '\uffa0': // Hangul letters without a shape
		return false
	}
	return unicode.IsPrint(r) && !unicode.In(r, unicode.Mn, unicode.Me, unicode.Other_Grapheme_Extend)
}
