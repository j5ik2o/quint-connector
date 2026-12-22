// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"strings"
	"testing"
)

func TestReportOfAPass(t *testing.T) {
	got, err := readReport(programResult{stdout: `{"outcome":"pass","seed":"0x1","traces":[{"trace_index":0,"steps_checked":3}]}` + "\n"})
	if err != nil || got.failure != nil || got.report.Seed != "0x1" || len(got.report.Traces) != 1 || got.report.Traces[0].StepsChecked != 3 {
		t.Errorf("got %+v, %v", got, err)
	}
}

func TestReportsThatProveNothing(t *testing.T) {
	const pass = `{"outcome":"pass","traces":[{"trace_index":0,"steps_checked":1}]}`
	fail := func(failure string) string { return `{"outcome":"fail","failure":` + failure + `}` }
	const reason = `{"kind":"DriverError","reason":"r"}`
	for name, output := range map[string]programResult{
		"a pass with exit code 1":     {1, pass, "the log"},
		"a pass and a signal":         {-1, pass, "the log"},
		"a failure with exit code 0":  {0, fail(reason), "the log"},
		"a pass without traces":       {0, `{"outcome":"pass","traces":[]}`, "the log"},
		"a pass with no list":         {0, `{"outcome":"pass","traces":null}`, "the log"},
		"a trace that is no object":   {0, `{"outcome":"pass","traces":[1]}`, "the log"},
		"a trace without a count":     {0, `{"outcome":"pass","traces":[{"trace_index":0}]}`, "the log"},
		"a count with a fraction":     {0, strings.Replace(pass, "1}", "1.0}", 1), "the log"},
		"a negative count":            {0, strings.Replace(pass, "1}", "-1}", 1), "the log"},
		"an unknown key":              {0, strings.Replace(pass, "{", `{"note":"x",`, 1), "the log"},
		"a repeated key":              {0, strings.Replace(pass, "{", `{"outcome":"fail",`, 1), "the log"},
		"a seed of the wrong type":    {0, strings.Replace(pass, "{", `{"seed":1,`, 1), "the log"},
		"an unknown outcome":          {0, `{"outcome":"skipped","traces":[]}`, "the log"},
		"an outcome of another type":  {0, `{"outcome":[],"traces":[]}`, "the log"},
		"a failure that is no object": {1, fail("null"), "the log"},
		"no kind":                     {1, fail(`{"reason":"r"}`), "the log"},
		"an unknown kind":             {1, fail(`{"kind":"Other","reason":"r"}`), "the log"},
		"a divergence without values": {1, fail(`{"kind":"Divergence","field":"x"}`), "the log"},
		"a value that is a number":    {1, fail(`{"kind":"Divergence","trace_index":0,"step_index":1,"action":"A","field":"x","expected":1,"actual":[]}`), "the log"},
		"an unknown side":             {1, fail(`{"kind":"MissingField","trace_index":0,"step_index":1,"action":"A","field":"x","missing_from":"None"}`), "the log"},
		"a position without a step":   {1, fail(`{"kind":"DriverError","trace_index":0,"reason":"r"}`), "the log"},
		"no output":                   {0, "", "the log"},
		"another text":                {0, "pass", "the log"},
		"two reports":                 {0, pass + pass, "the log"},
	} {
		got, err := readReport(output)
		if err == nil {
			t.Errorf("%s: got %+v", name, got)
		} else if text := err.Error(); !strings.Contains(text, "cannot read the report") || !strings.Contains(text, "the log") {
			t.Errorf("%s: got the error %s", name, text)
		}
	}
}

func TestMessagesOfFailures(t *testing.T) {
	const position = `"trace_index":0,"step_index":3,"action":"Add"`
	for failure, want := range map[string]string{
		`{"kind":"Divergence",` + position + `,"field":"x","expected":[],"actual":{"#tup":[]}}`: "trace 0 step 3 action Add: field x diverged: expected [], actual ()",
		`{"kind":"MissingField",` + position + `,"field":"x","missing_from":"Both"}`:            "trace 0 step 3 action Add: field x is missing from both states",
		`{"kind":"DriverError",` + position + `,"reason":"r"}`:                                  "trace 0 step 3 action Add: driver error: r",
		`{"kind":"DriverError","reason":"r"}`:                                                   "driver error: r",
		`{"kind":"UnknownAction",` + position + `}`:                                             `trace 0 step 3: unknown action "Add"`,
		`{"kind":"UnreadableStep",` + position + `,"reason":"r"}`:                               "trace 0 step 3 action Add is unreadable: r",
		`{"kind":"UnreadableStep","trace_index":0,"step_index":3,"reason":"r"}`:                 "trace 0 step 3 is unreadable: r",
		`{"kind":"EmptyTrace","trace_index":2}`:                                                 "trace 2 has zero states",
		`{"kind":"InvalidConfig","reason":"r"}`:                                                 "invalid config: r",
	} {
		got, err := readReport(programResult{1, `{"outcome":"fail","seed":"0x1","failure":` + failure + `}`, ""})
		if err != nil {
			t.Errorf("%s: %v", failure, err)
		} else if got.failure.String() != want || got.failure.Seed != "0x1" {
			t.Errorf("got %q with the seed %s, want %q", got.failure, got.failure.Seed, want)
		}
	}
}
