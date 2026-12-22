// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint_test

import (
	"encoding/json"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"reflect"
	"runtime"
	"testing"

	"github.com/j5ik2o/quint-connector/adapters/go/quint"
)

const conformance = "../../../spec/conformance"

type suite struct {
	CompareFields []string `json:"compare_fields"`
	KnownActions  []string `json:"known_actions"`
	Traces        []struct {
		File    string
		Correct struct {
			Outcome      string
			StepsChecked int `json:"steps_checked"`
		}
		Broken struct {
			Outcome    string
			Kind       string
			TraceIndex int `json:"trace_index"`
			StepIndex  int `json:"step_index"`
			Action     string
			Field      string
			Expected   json.RawMessage
			Actual     json.RawMessage
		}
	}
}

func readSuite(t *testing.T, directory string) (suite, []string) {
	t.Helper()
	text, err := os.ReadFile(filepath.Join(directory, "expected.json"))
	if err != nil {
		t.Fatal(err)
	}
	var expected suite
	if err := json.Unmarshal(text, &expected); err != nil {
		t.Fatal(err)
	}
	files := make([]string, len(expected.Traces))
	for i, trace := range expected.Traces {
		files[i] = filepath.Join(directory, trace.File)
	}
	return expected, files
}

func TestConformance(t *testing.T) {
	for _, test := range []struct {
		driver, directory string
		count             int
		config            quint.Config
	}{
		{"counter", conformance, 10, counterConfig},
		{"values", filepath.Join(conformance, "values"), 3, valuesConfig},
	} {
		expected, files := readSuite(t, test.directory)
		if len(files) != test.count {
			t.Fatalf("%s has %d traces, want %d", test.driver, len(files), test.count)
		}
		if !reflect.DeepEqual(test.config, quint.Config{CompareFields: expected.CompareFields, KnownActions: expected.KnownActions}) {
			t.Errorf("the configuration of %s differs from expected.json", test.driver)
		}

		for _, restart := range []bool{false, true} {
			t.Run(fmt.Sprintf("%s, restart %t", test.driver, restart), func(t *testing.T) {
				t.Parallel()
				report := quint.ReplayFile{
					Driver: quint.TestBinary(test.driver), Traces: files, Options: quint.Options{RestartPerTrace: restart},
				}.MustPass(t)
				var want []quint.ReplayedTrace
				for i, trace := range expected.Traces {
					if trace.Correct.Outcome != "pass" {
						t.Fatalf("%s: unexpected outcome", trace.File)
					}
					want = append(want, quint.ReplayedTrace{TraceIndex: i, StepsChecked: trace.Correct.StepsChecked})
				}
				if !reflect.DeepEqual(report.Traces, want) {
					t.Errorf("got %v, want %v", report.Traces, want)
				}
			})
		}

		// A run stops at the first failure, so each trace needs a run of its own. Its trace index is then 0.
		for i, trace := range expected.Traces {
			broken := trace.Broken
			if broken.Outcome != "fail" || broken.TraceIndex != i {
				t.Fatalf("%s: unexpected record", trace.File)
			}
			t.Run(trace.File, func(t *testing.T) {
				t.Parallel()
				got := quint.ReplayFile{Driver: quint.TestBinary(test.driver + "-broken"), Traces: files[i : i+1]}.MustFail(t)
				if !quint.Equal(got.Expected, decode(t, broken.Expected)) || !quint.Equal(got.Actual, decode(t, broken.Actual)) {
					t.Errorf("got the values %v and %v", got.Expected, got.Actual)
				}
				got.Expected, got.Actual = nil, nil
				want := quint.Failure{
					Kind: quint.FailureKind(broken.Kind), StepIndex: broken.StepIndex, Action: broken.Action, Field: broken.Field,
				}
				if got != want {
					t.Errorf("got %+v, want %+v", got, want)
				}
			})
		}
	}
}

func decode(t *testing.T, encoded json.RawMessage) quint.Value {
	t.Helper()
	value, err := quint.Decode(encoded)
	if err != nil {
		t.Fatal(err)
	}
	return value
}

func TestDriverThatIsAProgram(t *testing.T) {
	t.Parallel()
	program := filepath.Join(t.TempDir(), "a driver")
	if runtime.GOOS == "windows" {
		program += ".exe"
	}
	if output, err := exec.Command("go", "build", "-o", program, "./testdata/standalone").CombinedOutput(); err != nil {
		t.Fatalf("%v\n%s", err, output)
	}
	report := quint.ReplayFile{Driver: quint.Command{program}, Traces: []string{conformance}}.MustPass(t)
	if len(report.Traces) != 10 {
		t.Errorf("got %d traces", len(report.Traces))
	}
}
