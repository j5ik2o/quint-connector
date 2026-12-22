// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"encoding/json"
	"errors"
	"fmt"
	"strconv"
)

const protocolVersion = "1"

// The requests of the program (spec/sidecar-protocol.md §3).
type (
	helloRequest struct {
		sameVersion bool
	}
	initRequest struct {
		trace uint64
		picks Picks
	}
	stepRequest struct {
		trace, step uint64
		action      string
		picks       Picks
	}
	shutdownRequest struct{}
)

func parseRequest(line []byte) (any, error) {
	document, err := parseJSON(line)
	if err != nil {
		return nil, err
	}
	object, isObject := document.(jsonObject)
	if !isObject {
		return nil, errors.New("a request must be a JSON object")
	}
	members := &members{rest: object}
	request := members.request()
	for key := range members.rest {
		members.fail("the request has the unknown key %q", key)
	}
	return request, members.err
}

// members takes the members of a request one by one. It keeps the first error.
type members struct {
	rest jsonObject
	err  error
}

func (m *members) request() any {
	switch op := m.text("op"); op {
	case "hello":
		number := m.integer("protocol_version")
		if number != protocolVersion {
			// Another version can have other keys. The program must still learn the version of this driver.
			m.rest = nil
		}
		return helloRequest{sameVersion: number == protocolVersion}
	case "init":
		return initRequest{trace: m.index("trace_index"), picks: m.picks()}
	case "step":
		return stepRequest{
			trace: m.index("trace_index"), step: m.index("step_index"), action: m.text("action"), picks: m.picks(),
		}
	case "shutdown":
		return shutdownRequest{}
	default:
		m.fail("unknown op %q", op)
		return nil
	}
}

func (m *members) fail(format string, arguments ...any) {
	if m.err == nil {
		m.err = fmt.Errorf(format, arguments...)
	}
}

func (m *members) take(key string) any {
	value, exists := m.rest[key]
	if !exists {
		m.fail("the request has no key %q", key)
	}
	delete(m.rest, key)
	return value
}

func (m *members) text(key string) string {
	text, isString := m.take(key).(string)
	if !isString {
		m.fail("%s must be a string", key)
	}
	return text
}

// integer returns the digits of a JSON integer that is not negative.
func (m *members) integer(key string) string {
	number, _ := m.take(key).(json.Number)
	digits := number.String()
	for _, c := range digits {
		if c < '0' || c > '9' {
			digits = ""
			break
		}
	}
	if digits == "" {
		m.fail("%s must be a JSON integer that is not negative", key)
	}
	return digits
}

func (m *members) index(key string) uint64 {
	digits := m.integer(key)
	index, err := strconv.ParseUint(digits, 10, 64)
	if err != nil {
		m.fail("%s is too large: %s", key, digits)
	}
	return index
}

func (m *members) picks() Picks {
	object, isObject := m.take("picks").(jsonObject)
	if !isObject {
		m.fail("picks must be an object")
		return Picks{}
	}
	picks, err := newPicks(object)
	if err != nil {
		m.fail("%w", err)
	}
	return picks
}
