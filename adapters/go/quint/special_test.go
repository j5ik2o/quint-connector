// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint_test

import (
	"errors"
	"fmt"
	"io"
	"net"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/j5ik2o/quint-connector/adapters/go/quint"
)

// special counts its steps, and does something unusual in each of them.
type special struct {
	count     int
	behaviour func() error
}

var specialConfig = quint.Config{CompareFields: []string{"count"}, KnownActions: []string{"Step"}}

// earlyOutput is a copy of the pointer from before the library redirects the standard output.
var earlyOutput = os.Stdout

const addressVariable = "QUINT_CONNECTOR_TEST_ADDRESS"

var behaviours = map[string]func() error{
	"write": func() error {
		fmt.Println("noise from fmt")
		fmt.Fprintln(earlyOutput, "noise from an early copy")
		child := exec.Command(os.Args[0], "-test.run=^$")
		child.Env = append(os.Environ(), fakeVariable+"=child")
		child.Stdin, child.Stdout = os.Stdin, os.Stdout
		if err := child.Run(); err != nil {
			return err
		}
		rest, err := io.ReadAll(os.Stdin)
		if len(rest) > 0 {
			return fmt.Errorf("the implementation got a request: %s", rest)
		}
		return err
	},
	"leave-a-process": func() error {
		child := exec.Command(os.Args[0], "-test.run=^$")
		child.Env = append(os.Environ(), fakeVariable+"=sleep")
		child.Stdout, child.Stderr = os.Stdout, os.Stderr
		return child.Start()
	},
	"fail":  func() error { return errors.New("a reason") },
	"panic": func() error { panic("a reason") },
	"wrong-type": func() error {
		var value quint.Value = quint.String("a")
		_ = value.(quint.Integer)
		return nil
	},
	"panic-in-goroutine": func() error {
		go panic("nobody can recover this")
		time.Sleep(time.Hour)
		return nil
	},
	"exit": func() error {
		os.Exit(0)
		return nil
	},
	"hang": func() error {
		if address := os.Getenv(addressVariable); address != "" {
			// The connection ends when this process ends.
			if _, err := net.Dial("tcp", address); err != nil {
				return err
			}
		}
		time.Sleep(time.Hour)
		return nil
	},
	"fail-in-close": nil,
}

// runHangingQuint stands in for Quint. It starts a trace, sends the directory of the traces, and never ends.
func runHangingQuint() {
	if os.Getenv(quintVariable) == "" || len(os.Args) < 2 {
		return
	}
	switch os.Args[1] {
	case "--version":
		version, err := os.ReadFile("../../../QUINT_VERSION")
		if err != nil {
			panic(err)
		}
		fmt.Print(string(version))
		os.Exit(0)
	case "run":
		pattern := os.Args[slices.Index(os.Args, "--out-itf")+1]
		// The file stays open, because Windows does not remove an open file.
		trace, err := os.Create(strings.Replace(pattern, "{seq}", "0", 1))
		if err != nil {
			panic(err)
		}
		test, err := net.Dial("tcp", os.Getenv(addressVariable))
		if err != nil {
			panic(err)
		}
		fmt.Fprintln(test, filepath.Dir(pattern))
		time.Sleep(time.Hour)
		trace.Close()
	}
}

func newSpecial(behaviour func() error) quint.InitFunc {
	return func(quint.Picks) (quint.Driver, error) { return &special{behaviour: behaviour}, nil }
}

func (s *special) Step(string, quint.Picks) error {
	s.count++
	if s.behaviour == nil {
		return nil
	}
	return s.behaviour()
}

func (s *special) Project() (quint.Record, error) {
	return quint.Record{"count": quint.Int(s.count)}, nil
}

func (s *special) Close() error {
	if s.behaviour == nil {
		return errors.New("cannot release")
	}
	return nil
}

// writeTrace writes a trace with two steps.
func writeTrace(t testing.TB) string {
	t.Helper()
	var states []string
	for i := range 3 {
		action := "Step"
		if i == 0 {
			action = "init"
		}
		states = append(states, fmt.Sprintf(
			`{"#meta":{"index":%d},"mbt::actionTaken":%q,"mbt::nondetPicks":{},"count":{"#bigint":"%d"}}`, i, action, i))
	}
	file := filepath.Join(t.TempDir(), "steps.itf.json")
	text := `{"#meta":{"format":"ITF","status":"ok"},"vars":["count"],"states":[` + strings.Join(states, ",") + `]}`
	if err := os.WriteFile(file, []byte(text), 0o600); err != nil {
		t.Fatal(err)
	}
	return file
}

func TestOutputOfTheImplementationDoesNotReachTheProgram(t *testing.T) {
	t.Parallel()
	log := logOf(t, mustPass(quint.ReplayFile{Driver: quint.TestBinary("write"), Traces: []string{writeTrace(t)}}))
	for _, noise := range []string{"noise from fmt", "noise from an early copy", "noise from a child"} {
		if !strings.Contains(log, noise) {
			t.Errorf("the log lacks %q:\n%s", noise, log)
		}
	}
}

func TestDriverCanLeaveAProcessBehind(t *testing.T) {
	testLeftProcess(t, "leave-a-process")
}

// testLeftProcess replays a trace with a driver that starts a process in each of its two steps.
func testLeftProcess(t *testing.T, behaviour string) {
	t.Helper()
	listener, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	defer listener.Close()
	t.Setenv(addressVariable, listener.Addr().String())
	start := time.Now()
	quint.ReplayFile{Driver: quint.TestBinary(behaviour), Traces: []string{writeTrace(t)}}.MustPass(t)
	if elapsed := time.Since(start); elapsed > 25*time.Second {
		t.Errorf("the replay waited %v for a process that it does not own", elapsed)
	}
	listener.(*net.TCPListener).SetDeadline(time.Now().Add(10 * time.Second))
	for range 2 {
		left, err := listener.Accept()
		if err != nil {
			t.Fatal(err)
		}
		defer left.Close()
		left.SetReadDeadline(time.Now().Add(100 * time.Millisecond))
		if _, err := left.Read(make([]byte, 1)); !os.IsTimeout(err) {
			t.Errorf("the replay ended a process that the driver left behind: %v", err)
		}
		// On Windows, go test fails if a process still uses the test binary at the end.
		left.(*net.TCPConn).CloseWrite()
		left.SetReadDeadline(time.Now().Add(10 * time.Second))
		if _, err := left.Read(make([]byte, 1)); os.IsTimeout(err) {
			t.Error("the process that the driver left behind does not end")
		}
	}
}

func TestDriverThatMisbehavesFails(t *testing.T) {
	trace := writeTrace(t)
	for _, test := range []struct {
		driver string
		step   int
		reason string
	}{
		{"fail", 1, "a reason"},
		{"panic", 1, "panic: a reason"},
		{"wrong-type", 1, "quint.String, not quint.Integer"},
		{"panic-in-goroutine", 1, "stdout"},
		{"exit", 1, "stdout"},
		{"hang", 1, ""},
		{"fail-in-close", -1, "cannot release"},
	} {
		t.Run(test.driver, func(t *testing.T) {
			t.Parallel()
			got := quint.ReplayFile{
				Driver: quint.TestBinary(test.driver), Traces: []string{trace}, Options: quint.Options{StepTimeout: 5 * time.Second},
			}.MustFail(t)
			if got.Kind != quint.DriverError || got.StepIndex != test.step || !strings.Contains(got.Reason, test.reason) {
				t.Errorf("got %v", got)
			}
		})
	}
}
