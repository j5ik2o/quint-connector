// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"bytes"
	"errors"
	"fmt"
	"io"
	"math/big"
	"strings"
	"testing"
)

const (
	hello    = `{"op":"hello","protocol_version":1}`
	greeting = `{"ok":true,"protocol_version":1,"compare_fields":["x"],"known_actions":["Act"]}`
	shutdown = `{"op":"shutdown"}`
	done     = `{"ok":true}`
	pick     = `{"p":{"tag":"Some","value":true},"none":{"tag":"None","value":{"#tup":[]}}}`
)

func initOf(trace any) string {
	return fmt.Sprintf(`{"op":"init","trace_index":%v,"picks":%s}`, trace, pick)
}

func stepOf(trace, step any, picks string) string {
	return fmt.Sprintf(`{"op":"step","trace_index":%v,"step_index":%v,"action":"Act","picks":%s}`, trace, step, picks)
}

func stateOf(value string) string { return `{"ok":true,"state":{"x":` + value + `}}` }

// echo is a driver whose state is the pick p. A function replaces a method.
type echo struct {
	picks   Picks
	step    func(picks Picks) error
	project func() (Record, error)
	close   func() error
}

func (e *echo) Step(_ string, picks Picks) error {
	e.picks = picks
	if e.step != nil {
		return e.step(picks)
	}
	return nil
}

func (e *echo) Project() (Record, error) {
	if e.project != nil {
		return e.project()
	}
	return Record{"x": e.picks.Get("p")}, nil
}

func (e *echo) Close() error {
	if e.close != nil {
		return e.close()
	}
	return nil
}

// exchange sends the requests to a new session. calls has one word for each call of the driver.
func exchange(requests string, template echo) (replies []string, exitCode int, calls string) {
	var names []string
	count := func(name string) { names = append(names, name) }
	init := func(picks Picks) (Driver, error) {
		count("init")
		driver := template
		driver.picks = picks
		driver.step = func(picks Picks) error {
			count("step")
			if template.step != nil {
				return template.step(picks)
			}
			return nil
		}
		driver.close = func() error {
			count("close")
			if template.close != nil {
				return template.close()
			}
			return nil
		}
		return &driver, nil
	}
	replies, exitCode = exchangeWith(requests, init)
	return replies, exitCode, strings.Join(names, " ")
}

func exchangeWith(requests string, init InitFunc) (replies []string, exitCode int) {
	s := session{config: Config{CompareFields: []string{"x"}, KnownActions: []string{"Act"}}, init: init, log: io.Discard}
	var out strings.Builder
	exitCode = s.serve(strings.NewReader(requests), &out)
	replies = strings.Split(out.String(), "\n")
	return replies[:len(replies)-1], exitCode
}

func lines(requests ...string) string { return strings.Join(requests, "\n") + "\n" }

// checkReplies compares the replies. A reply that starts with "error: " stands for an error that contains the rest.
func checkReplies(t *testing.T, name string, got []string, want ...string) {
	t.Helper()
	if len(got) != len(want) {
		t.Errorf("%s: got %d replies, want %d: %q", name, len(got), len(want), got)
		return
	}
	for i, reply := range want {
		reason, isError := strings.CutPrefix(reply, "error: ")
		if !isError && got[i] == reply {
			continue
		}
		document, err := parseJSON([]byte(got[i]))
		if err != nil {
			t.Fatalf("%s: reply %d is %q: %v", name, i, got[i], err)
		}
		object := document.(jsonObject)
		message, _ := object["error"].(string)
		if !isError || object["ok"] != false || len(object) != 2 || message == "" || !strings.Contains(message, reason) {
			t.Errorf("%s: reply %d is %s, want %s", name, i, got[i], reply)
		}
	}
}

func TestACompleteExchange(t *testing.T) {
	large := `{"p":{"tag":"Some","value":{"#bigint":"123456789012345678901234567890"}}}`
	requests := hello + "\r\n" + lines(initOf(4), stepOf(4, 1, large), stepOf(4, 2, pick), initOf(5), stepOf(5, 1, large), shutdown)
	replies, exitCode, calls := exchange(requests+"after the end", echo{})
	number := stateOf(`{"#bigint":"123456789012345678901234567890"}`)
	checkReplies(t, "exchange", replies, greeting, stateOf("true"), number, stateOf("true"), stateOf("true"), number, done)
	if exitCode != 0 || calls != "init step step close init step close" {
		t.Errorf("got the exit code %d and the calls %s", exitCode, calls)
	}
}

func TestTheOrderOfRequests(t *testing.T) {
	const otherVersion = `{"op":"hello","protocol_version":99999999999999999999,"new":null}`
	const maximum = "18446744073709551615"
	for name, test := range map[string]struct {
		requests []string
		want     []string
	}{
		"shutdown alone":             {[]string{shutdown}, []string{done}},
		"init before hello":          {[]string{initOf(0), shutdown}, []string{"error: before a successful hello", done}},
		"step before hello":          {[]string{stepOf(0, 1, pick)}, []string{"error: without a successful init"}},
		"step before init":           {[]string{hello, stepOf(0, 1, pick)}, []string{greeting, "error: without a successful init"}},
		"hello twice":                {[]string{hello, hello}, []string{greeting, "error: not the first request"}},
		"hello in a trace":           {[]string{hello, initOf(0), hello, stepOf(0, 1, pick)}, []string{greeting, stateOf("true"), "error: not the first request", "error: without a successful init"}},
		"init after a second hello":  {[]string{hello, hello, initOf(0)}, []string{greeting, "error: not the first request", stateOf("true")}},
		"init after another version": {[]string{otherVersion, initOf(0), hello, shutdown}, []string{greeting, "error: before a successful hello", "error: not the first request", done}},
		"a step is skipped":          {[]string{hello, initOf(0), stepOf(0, 2, pick)}, []string{greeting, stateOf("true"), "error: expected step 1"}},
		"step 0":                     {[]string{hello, initOf(0), stepOf(0, 0, pick)}, []string{greeting, stateOf("true"), "error: expected step 1"}},
		"a step is repeated":         {[]string{hello, initOf(0), stepOf(0, 1, pick), stepOf(0, 1, pick)}, []string{greeting, stateOf("true"), stateOf("true"), "error: expected step 2"}},
		"a step of another trace":    {[]string{hello, initOf(0), stepOf(1, 1, pick)}, []string{greeting, stateOf("true"), "error: of trace 1"}},
		"a trace is skipped":         {[]string{hello, initOf(0), initOf(2)}, []string{greeting, stateOf("true"), "error: trace 2 does not follow trace 0"}},
		"a trace is repeated":        {[]string{hello, initOf(0), initOf(0)}, []string{greeting, stateOf("true"), "error: does not follow"}},
		"a trace goes back":          {[]string{hello, initOf(1), initOf(0)}, []string{greeting, stateOf("true"), "error: does not follow"}},
		"the index does not wrap":    {[]string{hello, initOf(maximum), initOf(0)}, []string{greeting, stateOf("true"), "error: does not follow"}},
		"an index without loss":      {[]string{hello, initOf("9007199254740993"), stepOf("9007199254740992", 1, pick)}, []string{greeting, stateOf("true"), "error: of trace 9007199254740992"}},
		"after an error, only the next trace": {
			[]string{hello, initOf(0), "x", stepOf(0, 1, pick), initOf(0), initOf(1), stepOf(1, 1, pick), shutdown},
			[]string{greeting, stateOf("true"), "error: malformed JSON", "error: without a successful init", "error: does not follow", stateOf("true"), stateOf("true"), done},
		},
	} {
		replies, exitCode, _ := exchange(lines(test.requests...), echo{})
		checkReplies(t, name, replies, test.want...)
		if isShutdown := test.requests[len(test.requests)-1] == shutdown; (exitCode == 0) != isShutdown {
			t.Errorf("%s: got the exit code %d", name, exitCode)
		}
	}
}

func TestHelloCannotFollowAFailedFirstRequest(t *testing.T) {
	for _, first := range []string{"not json", `{"op":"hello"}`, `{"op":"hello","protocol_version":1,"x":1}`, initOf(0)} {
		replies, exitCode, calls := exchange(lines(first, hello, initOf(0), shutdown), echo{})
		checkReplies(t, first, replies, "error: ", "error: not the first request", "error: before a successful hello", done)
		if exitCode != 0 || calls != "" {
			t.Errorf("%s: got the exit code %d and the calls %s", first, exitCode, calls)
		}
	}
}

func TestTheInputEnds(t *testing.T) {
	for name, test := range map[string]struct {
		requests string
		replies  int
		calls    string
	}{
		"at once":                       {"", 0, ""},
		"after hello":                   {lines(hello), 1, ""},
		"in a trace":                    {lines(hello, initOf(0)), 2, "init close"},
		"in a line without a line feed": {hello + "\n" + shutdown, 1, ""},
	} {
		replies, exitCode, calls := exchange(test.requests, echo{})
		if len(replies) != test.replies || exitCode != 1 || calls != test.calls {
			t.Errorf("%s: got %q, the exit code %d, and the calls %s", name, replies, exitCode, calls)
		}
	}
}

func TestWrongRequestsDoNotReachTheDriver(t *testing.T) {
	picks := func(text string) string { return `{"op":"init","trace_index":0,"picks":` + text + `}` }
	deep := func(levels int) string {
		return picks(`{"p":{"tag":"Some","value":` + strings.Repeat("[", levels) + strings.Repeat("]", levels) + `}}`)
	}
	for request, reason := range map[string]string{
		"":                                  "malformed JSON",
		"\x00":                              "malformed JSON",
		"{\"op\":\"\xff\"}":                 "UTF-8",
		"\uFEFF" + shutdown:                 "malformed JSON",
		"[]":                                "must be a JSON object",
		"null":                              "must be a JSON object",
		"{}":                                `no key "op"`,
		`{"op":1}`:                          "op must be a string",
		`{"op":"other"}`:                    `unknown op "other"`,
		`{"op":"Shutdown"}`:                 "unknown op",
		`{"OP":"shutdown"}`:                 `no key "op"`,
		`{"op":"shutdown","x":1}`:           `unknown key "x"`,
		`{"op":"shutdown","op":"shutdown"}`: "twice",
		`{"op":"init","picks":{}}`:          `no key "trace_index"`,
		`{"op":"init","trace_index":0}`:     `no key "picks"`,
		initOf("-1"):                        "JSON integer",
		initOf("-0"):                        "JSON integer",
		initOf("0.0"):                       "JSON integer",
		initOf("0e0"):                       "JSON integer",
		initOf(`"0"`):                       "JSON integer",
		initOf("18446744073709551616"):      "too large",
		picks("null"):                       "picks must be an object",
		picks("[]"):                         "picks must be an object",
		picks(`{"p":true}`):                 "neither Some nor None",
		picks(`{"p":null}`):                 "null",
		picks(`{"p":{"tag":"None"}}`):       "neither Some nor None",
		picks(`{"p":{"tag":"None","value":true}}`):          "neither Some nor None",
		picks(`{"p":{"tag":"None","value":[]}}`):            "neither Some nor None",
		picks(`{"p":{"tag":"Some","value":true,"x":true}}`): "neither Some nor None",
		picks(`{"p":{"tag":"Some","value":3}}`):             "not a Quint value",
		picks(`{"#p":{"tag":"Some","value":true}}`):         "must not start with #",
		deep(125): "nested",
	} {
		replies, exitCode, calls := exchange(lines(hello, request, shutdown), echo{})
		checkReplies(t, request, replies, greeting, "error: "+reason, done)
		if exitCode != 0 || calls != "" {
			t.Errorf("%s: got the exit code %d and the calls %s", request, exitCode, calls)
		}
	}
	replies, _, _ := exchange(lines(hello, deep(124)), echo{})
	if len(replies) != 2 || !strings.HasPrefix(replies[1], `{"ok":true`) {
		t.Errorf("the deepest pick was not accepted: %q", replies)
	}

	for request, reason := range map[string]string{
		strings.Replace(stepOf(0, 1, pick), "Act", "act", 1):              `unknown action "act"`,
		strings.Replace(stepOf(0, 1, pick), `"Act"`, "1", 1):              "action must be a string",
		strings.Replace(stepOf(0, 1, pick), "Act", `Act\u0000`, 1):        "unknown action",
		strings.Replace(stepOf(0, 1, pick), `"step_index":1,`, "", 1):     `no key "step_index"`,
		strings.Replace(stepOf(0, 1, pick), `"op"`, `"state":{},"op"`, 1): `unknown key "state"`,
		stepOf(0, "1.0", pick): "JSON integer",
		stepOf(0, 1, "[]"):     "picks must be an object",
	} {
		replies, _, calls := exchange(lines(hello, initOf(0), request, stepOf(0, 1, pick), shutdown), echo{})
		checkReplies(t, request, replies, greeting, stateOf("true"), "error: "+reason, "error: without a successful init", done)
		if calls != "init close" {
			t.Errorf("%s: got the calls %s", request, calls)
		}
	}
}

func TestWrongVersionsOfHello(t *testing.T) {
	for _, version := range []string{`"1"`, "1.0", "1e0", "-1", "null", "true"} {
		replies, _, _ := exchange(lines(`{"op":"hello","protocol_version":`+version+`}`), echo{})
		checkReplies(t, version, replies, "error: protocol_version must be a JSON integer")
	}
}

func TestLinesHaveNoLimit(t *testing.T) {
	text := `"` + strings.Repeat("a", 1<<20) + `"`
	replies, _, _ := exchange(lines(hello, initOf(0), stepOf(0, 1, `{"p":{"tag":"Some","value":`+text+`}}`)), echo{})
	if len(replies) != 3 || replies[2] != stateOf(text) {
		t.Error("the text did not come back")
	}
}

func TestPicks(t *testing.T) {
	for name, test := range map[string]struct {
		step func(picks Picks) error
		want string
	}{
		"a pick that is None":     {func(picks Picks) error { picks.Get("none"); return nil }, `error: the pick "none" is None`},
		"an absent pick":          {func(picks Picks) error { picks.Get("absent"); return nil }, `error: no pick "absent"`},
		"an absent optional pick": {func(picks Picks) error { picks.Lookup("absent"); return nil }, `error: no pick "absent"`},
		"optional picks": {func(picks Picks) error {
			if _, isSome := picks.Lookup("none"); isSome {
				return errors.New("none")
			}
			if value, isSome := picks.Lookup("p"); !isSome || value != Bool(true) {
				return errors.New("p")
			}
			return nil
		}, stateOf("true")},
	} {
		replies, _, _ := exchange(lines(hello, initOf(0), stepOf(0, 1, pick)), echo{step: test.step})
		checkReplies(t, name, replies, greeting, stateOf("true"), test.want)
	}
}

type silentError struct{}

func (silentError) Error() string { return " " }

type brokenError struct{ inner error }

func (e *brokenError) Error() string { return e.inner.Error() }

func TestFailuresOfAStepEndTheTrace(t *testing.T) {
	for reason, step := range map[string]func(Picks) error{
		"a \"reason\"":    func(Picks) error { return errors.New("a \"reason\"\n") },
		"panic: a reason": func(Picks) error { panic("a reason") },
		"panic: an error": func(Picks) error { panic(errors.New("an error")) },
		"index out of range": func(Picks) error {
			var none []int
			_ = none[len(none)]
			return nil
		},
		"\uFFFD":            func(Picks) error { return errors.New("\xff") },
		"quint.silentError": func(Picks) error { return silentError{} },
		"PANIC":             func(Picks) error { return &brokenError{} },
	} {
		requests := lines(hello, initOf(0), stepOf(0, 1, pick), stepOf(0, 1, pick), stepOf(0, 2, pick), initOf(1), shutdown)
		replies, exitCode, calls := exchange(requests, echo{step: step})
		checkReplies(t, reason, replies, greeting, stateOf("true"), "error: "+reason,
			"error: without a successful init", "error: without a successful init", stateOf("true"), done)
		if exitCode != 0 || calls != "init step close init close" {
			t.Errorf("%s: got the exit code %d and the calls %s", reason, exitCode, calls)
		}
	}
}

func TestFailuresOfTheInitFunc(t *testing.T) {
	shared := &echo{project: func() (Record, error) { return Record{"x": Int(1)}, nil }}
	for reason, init := range map[string]InitFunc{
		"no database":        func(Picks) (Driver, error) { return nil, errors.New("no database") },
		"panic: broken":      func(Picks) (Driver, error) { panic("broken") },
		"returned no driver": func(Picks) (Driver, error) { return nil, nil },
		"nil pointer":        nil,
	} {
		replies, exitCode := exchangeWith(lines(hello, initOf(0), stepOf(0, 1, pick), shutdown), init)
		checkReplies(t, reason, replies, greeting, "error: "+reason, "error: without a successful init", done)
		if exitCode != 0 {
			t.Errorf("%s: got the exit code %d", reason, exitCode)
		}
	}
	replies, _ := exchangeWith(lines(hello, initOf(0), initOf(1)), func(Picks) (Driver, error) { return shared, nil })
	checkReplies(t, "the same driver", replies, greeting, stateOf(`{"#bigint":"1"}`), "error: new driver for each trace")
}

func TestProjections(t *testing.T) {
	state := func(state Record) func() (Record, error) { return func() (Record, error) { return state, nil } }
	for name, test := range map[string]struct {
		project func() (Record, error)
		want    string
	}{
		"variables named tag and value": {state(Record{"tag": String("a"), "value": Bool(true)}), `{"ok":true,"state":{"tag":"a","value":true}}`},
		"no variables":                  {state(Record{}), `{"ok":true,"state":{}}`},
		"no state":                      {state(nil), "error: no state"},
		"an error":                      {func() (Record, error) { return Record{}, errors.New("a reason") }, "error: a reason"},
		"a panic":                       {func() (Record, error) { panic("a reason") }, "error: panic: a reason"},
		"a missing value":               {state(Record{"x": nil}), `error: "x": expected a Quint value`},
		"a reserved name":               {state(Record{"#x": Bool(true)}), "error: must not start with #"},
		"a record like a variant":       {state(Record{"x": Record{"tag": String("a"), "value": Bool(true)}}), "error: quint.Variant"},
		"a repeated element":            {state(Record{"x": Set{Int(1), BigInt(big.NewInt(1))}}), "error: twice"},
	} {
		replies, _, _ := exchange(lines(hello, initOf(0)), echo{project: test.project})
		checkReplies(t, name, replies, greeting, test.want)
	}
}

func TestFailuresOfClose(t *testing.T) {
	for reason, close := range map[string]func() error{
		"still busy":        func() error { return errors.New("still busy") },
		"panic: still busy": func() error { panic("still busy") },
	} {
		replies, exitCode, calls := exchange(lines(hello, initOf(0), shutdown), echo{close: close})
		checkReplies(t, reason, replies, greeting, stateOf("true"), "error: "+reason)
		if exitCode != 1 || calls != "init close" {
			t.Errorf("%s: got the exit code %d and the calls %s", reason, exitCode, calls)
		}
		// The first error stays, and the implementation is not released twice.
		replies, exitCode, calls = exchange(lines(hello, initOf(0), "x", shutdown), echo{close: close})
		checkReplies(t, reason, replies, greeting, stateOf("true"), "error: malformed JSON", done)
		if exitCode != 0 || calls != "init close" {
			t.Errorf("%s: got the exit code %d and the calls %s", reason, exitCode, calls)
		}
	}
}

func TestAConfigIsSentAsItIs(t *testing.T) {
	for want, config := range map[string]Config{
		`{"ok":true,"protocol_version":1,"compare_fields":[],"known_actions":[]}`:             {},
		`{"ok":true,"protocol_version":1,"compare_fields":["b","a"],"known_actions":["\"x"]}`: {[]string{"b", "a"}, []string{`"x`}},
		"error: UTF-8": {[]string{"\xff"}, nil},
	} {
		s := session{config: config, log: io.Discard}
		reply, _, _ := s.answer([]byte(hello))
		checkReplies(t, want, []string{string(reply)}, want)
	}
}

type brokenPipe struct{}

func (brokenPipe) Write([]byte) (int, error) { return 0, errors.New("broken pipe") }

func TestAReplyThatCannotBeWritten(t *testing.T) {
	s := session{log: io.Discard}
	if exitCode := s.serve(strings.NewReader(lines(shutdown)), brokenPipe{}); exitCode != 1 {
		t.Errorf("got the exit code %d", exitCode)
	}
}

func TestCloseAfterAFailureComesAfterTheReply(t *testing.T) {
	var replies bytes.Buffer
	var atClose string
	driver := &echo{
		step:  func(Picks) error { return errors.New("the reason") },
		close: func() error { atClose = replies.String(); return nil },
	}
	s := &session{
		config: Config{CompareFields: []string{"x"}, KnownActions: []string{"Act"}},
		init:   func(picks Picks) (Driver, error) { driver.picks = picks; return driver, nil },
		log:    io.Discard,
	}
	s.serve(strings.NewReader(lines(hello, initOf(0), stepOf(0, 1, pick), shutdown)), &replies)
	if !strings.HasSuffix(atClose, `{"ok":false,"error":"the reason"}`+"\n") {
		t.Errorf("close came after %q", atClose)
	}
}
