// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"fmt"
	"os"
)

// Config names what the program compares, and the actions of a driver.
type Config struct {
	// CompareFields are the state variables that the program compares after every step, in order.
	CompareFields []string
	// KnownActions are the actions that [Driver.Step] accepts. The action init is implied.
	KnownActions []string
}

// Driver connects one implementation to the specification, for one trace.
//
// An error or a panic fails the replay with its message. If a driver also has the method Close() error, the package
// calls it when the trace ends.
type Driver interface {
	// Step executes one action. It returns when the effect of the action is complete.
	Step(action string, picks Picks) error
	// Project returns the state of the implementation, with a value for each name in Config.CompareFields.
	Project() (Record, error)
}

// InitFunc creates a new driver, with a new implementation, from the picks of state 0. The package calls it at the
// start of every trace.
type InitFunc func(picks Picks) (Driver, error)

// Picks holds the nondeterministic picks of one state of a trace.
type Picks struct {
	// The value is nil for None.
	values map[string]Value
}

// Get returns a pick that the action needs. It panics if the pick is absent or None, and the panic fails the replay.
func (p Picks) Get(name string) Value {
	value, isSome := p.Lookup(name)
	if !isSome {
		panic(fmt.Sprintf("the pick %q is None, but the action needs it", name))
	}
	return value
}

// Lookup returns a pick that only some branches of the action use. The result is false if the pick is None. Lookup
// panics if the pick is absent, because the name is then wrong.
func (p Picks) Lookup(name string) (Value, bool) {
	value, known := p.values[name]
	if !known {
		panic(fmt.Sprintf("the request has no pick %q", name))
	}
	return value, value != nil
}

func newPicks(json jsonObject) (Picks, error) {
	record, err := decodeFields(json)
	if err != nil {
		return Picks{}, fmt.Errorf("picks: %w", err)
	}
	picks := Picks{make(map[string]Value, len(record))}
	for name, value := range record {
		option, _ := value.(Variant)
		switch {
		case option.Tag == "Some":
			picks.values[name] = option.Value
		case option.Tag == "None" && Equal(option.Value, Tuple{}):
			picks.values[name] = nil
		default:
			return Picks{}, fmt.Errorf("the pick %q is neither Some nor None", name)
		}
	}
	return picks, nil
}

// RunDriver answers the requests of the quint-connector program, and then exits the process. Call it from the function
// main of a driver that is a program of its own. A test uses [ServeDrivers] instead.
//
// From this call on, standard output goes to standard error, and standard input is empty.
func RunDriver(config Config, init InitFunc) {
	os.Exit(runDriver(config, init))
}

func runDriver(config Config, init InitFunc) int {
	requests, replies, err := claimStandardStreams()
	if err != nil {
		fmt.Fprintln(os.Stderr, "quint-connector: cannot redirect the standard streams:", err)
		return 1
	}
	s := session{config: config, init: init, log: os.Stderr}
	return s.serve(requests, replies)
}
