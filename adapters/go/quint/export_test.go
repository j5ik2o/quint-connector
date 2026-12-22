// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

// Decode reads a value in the encoding of spec/itf.md §3.
func Decode(document []byte) (Value, error) {
	json, err := parseJSON(document)
	if err != nil {
		return nil, err
	}
	return decodeValue(json)
}

// Version is the version of the library.
const Version = version
