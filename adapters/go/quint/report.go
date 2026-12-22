// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"encoding/json"
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"
)

// Report is the report of a replay that passed.
type Report struct {
	// Seed is the seed of the traces, or empty if it is not known.
	Seed string
	// Traces has one entry for each trace, in order. There is at least one.
	Traces []ReplayedTrace
}

// ReplayedTrace is a trace that passed.
type ReplayedTrace struct {
	// TraceIndex is the position of the trace in the replay, from 0.
	TraceIndex int
	// StepsChecked is the number of steps after the initial state.
	StepsChecked int
}

// FailureKind says what went wrong (spec/replay-protocol.md §4).
type FailureKind string

// The kinds of failures.
const (
	Divergence     FailureKind = "Divergence"
	MissingField   FailureKind = "MissingField"
	DriverError    FailureKind = "DriverError"
	UnknownAction  FailureKind = "UnknownAction"
	UnreadableStep FailureKind = "UnreadableStep"
	EmptyTrace     FailureKind = "EmptyTrace"
	InvalidConfig  FailureKind = "InvalidConfig"
)

// Failure is the first failure that the program found. Its String method returns the message of the program.
type Failure struct {
	Kind FailureKind
	// Seed is the seed of the traces, or empty if it is not known.
	Seed string
	// TraceIndex is the position of the trace in the replay, from 0. It is -1 if the failure belongs to no trace.
	TraceIndex int
	// StepIndex is the step in the trace. Step 0 is the initial state. It is -1 if the failure belongs to no step.
	StepIndex int
	// Action is the action of the step, or empty if it is not known.
	Action string
	// Field is the first compared field that differs or is missing.
	Field string
	// Expected is the value in the specification, and Actual the value in the implementation. They are nil unless Kind
	// is Divergence.
	Expected, Actual Value
	// MissingFrom is "Specification", "Implementation", or "Both" if Kind is MissingField.
	MissingFrom string
	// Reason says why the step or the driver failed.
	Reason string
}

var missingFrom = map[string]string{
	"Specification":  "the specification state",
	"Implementation": "the implementation state",
	"Both":           "both states",
}

func (f Failure) String() string {
	step := fmt.Sprintf("trace %d step %d", f.TraceIndex, f.StepIndex)
	position := step
	if f.Action != "" {
		position += " action " + f.Action
	}
	switch f.Kind {
	case Divergence:
		return fmt.Sprintf("%s: field %s diverged: expected %s, actual %s", position, f.Field, text(f.Expected), text(f.Actual))
	case MissingField:
		return fmt.Sprintf("%s: field %s is missing from %s", position, f.Field, missingFrom[f.MissingFrom])
	case DriverError:
		if f.TraceIndex < 0 {
			return "driver error: " + f.Reason
		}
		return fmt.Sprintf("%s: driver error: %s", position, f.Reason)
	case UnknownAction:
		return fmt.Sprintf("%s: unknown action %s", step, quote(f.Action))
	case UnreadableStep:
		return fmt.Sprintf("%s is unreadable: %s", position, f.Reason)
	case EmptyTrace:
		return fmt.Sprintf("trace %d has zero states", f.TraceIndex)
	default:
		return "invalid config: " + f.Reason
	}
}

// result is a report of the program. The replay passed if failure is nil.
type result struct {
	report  Report
	failure *Failure
	log     string
}

// readReport reads the format of spec/sidecar-protocol.md §5.2. Anything that does not prove a pass or a failure is an
// error.
func readReport(output programResult) (result, error) {
	log := strings.TrimSpace(output.stderr)
	if output.stdout == "" && output.exitCode != 0 {
		return result{}, fmt.Errorf("quint-connector stopped before it could replay a trace\n%s", log)
	}
	outcome, err := decodeReport([]byte(output.stdout))
	if err == nil && (outcome.failure == nil) != (output.exitCode == 0) {
		err = errors.New("the exit code contradicts the report")
	}
	if err != nil {
		return result{}, fmt.Errorf("cannot read the report of quint-connector: %w (exit code %d)\n%s", err, output.exitCode, log)
	}
	outcome.log = log
	return outcome, nil
}

func decodeReport(text []byte) (result, error) {
	document, err := parseJSON(text)
	if err != nil {
		return result{}, err
	}
	r := reader{}
	report := r.object(document)
	seed := ""
	if value, exists := report["seed"]; exists {
		seed = r.text(value)
		delete(report, "seed")
	}
	outcome := result{}
	switch report["outcome"] {
	case "pass":
		r.requireKeys(report, "outcome", "traces")
		outcome.report = Report{Seed: seed, Traces: r.traces(report["traces"])}
	case "fail":
		r.requireKeys(report, "outcome", "failure")
		failure := r.failure(r.object(report["failure"]))
		failure.Seed = seed
		outcome.failure = &failure
	default:
		r.fail("the outcome is neither pass nor fail")
	}
	return outcome, r.err
}

// reader reads parts of a report. It keeps the first error.
type reader struct {
	err error
}

var position = []string{"trace_index", "step_index", "action"}

// failureKeys has the keys of each kind of failure, without "kind". Some kinds have two forms.
var failureKeys = map[FailureKind][][]string{
	Divergence:     {with(position, "field", "expected", "actual")},
	MissingField:   {with(position, "field", "missing_from")},
	DriverError:    {{"reason"}, with(position, "reason")},
	UnknownAction:  {position},
	UnreadableStep: {{"trace_index", "step_index", "reason"}, with(position, "reason")},
	EmptyTrace:     {{"trace_index"}},
	InvalidConfig:  {{"reason"}},
}

func with(keys []string, more ...string) []string {
	return append(slices.Clone(keys), more...)
}

func (r *reader) failure(json jsonObject) Failure {
	failure := Failure{TraceIndex: -1, StepIndex: -1, Kind: FailureKind(r.text(json["kind"]))}
	forms, known := failureKeys[failure.Kind]
	if !known {
		r.fail("unknown kind %q", failure.Kind)
	}
	delete(json, "kind")
	if known && !slices.ContainsFunc(forms, func(keys []string) bool { return hasKeys(json, keys) }) {
		r.fail("a %s has the wrong keys", failure.Kind)
	}
	for key, value := range json {
		switch key {
		case "trace_index":
			failure.TraceIndex = r.index(value)
		case "step_index":
			failure.StepIndex = r.index(value)
		case "action":
			failure.Action = r.text(value)
		case "field":
			failure.Field = r.text(value)
		case "expected":
			failure.Expected = r.value(value)
		case "actual":
			failure.Actual = r.value(value)
		case "missing_from":
			failure.MissingFrom = r.text(value)
			if missingFrom[failure.MissingFrom] == "" {
				r.fail("missing_from has the unknown value %q", failure.MissingFrom)
			}
		case "reason":
			failure.Reason = r.text(value)
		}
	}
	return failure
}

func (r *reader) traces(json any) []ReplayedTrace {
	items, isArray := json.([]any)
	if !isArray || len(items) == 0 {
		r.fail("it names no trace")
	}
	traces := make([]ReplayedTrace, len(items))
	for i, item := range items {
		trace := r.object(item)
		r.requireKeys(trace, "trace_index", "steps_checked")
		traces[i] = ReplayedTrace{TraceIndex: r.index(trace["trace_index"]), StepsChecked: r.index(trace["steps_checked"])}
	}
	return traces
}

func (r *reader) fail(format string, arguments ...any) {
	if r.err == nil {
		r.err = fmt.Errorf(format, arguments...)
	}
}

func (r *reader) object(json any) jsonObject {
	object, isObject := json.(jsonObject)
	if !isObject {
		r.fail("expected an object")
	}
	return object
}

func (r *reader) text(json any) string {
	text, isString := json.(string)
	if !isString {
		r.fail("expected a string")
	}
	return text
}

func (r *reader) index(value any) int {
	number, _ := value.(json.Number)
	index, err := strconv.ParseUint(number.String(), 10, 63)
	if err != nil {
		r.fail("expected an integer that is not negative")
	}
	return int(index)
}

func (r *reader) value(json any) Value {
	value, err := decodeValue(json)
	if err != nil {
		r.fail("%w", err)
	}
	return value
}

func (r *reader) requireKeys(json jsonObject, keys ...string) {
	if !hasKeys(json, keys) {
		r.fail("an object must have exactly the keys %s", strings.Join(keys, ", "))
	}
}

func hasKeys(json jsonObject, keys []string) bool {
	return len(json) == len(keys) && !slices.ContainsFunc(keys, func(key string) bool {
		_, exists := json[key]
		return !exists
	})
}
