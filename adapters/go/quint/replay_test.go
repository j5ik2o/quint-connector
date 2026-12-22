// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint_test

import (
	"bufio"
	"errors"
	"fmt"
	"io/fs"
	"net"
	"os"
	"os/exec"
	"os/signal"
	"path/filepath"
	"runtime"
	"strings"
	"syscall"
	"testing"
	"time"

	"github.com/j5ik2o/quint-connector/adapters/go/quint"
)

const (
	fakeVariable   = "QUINT_CONNECTOR_TEST_FAKE"
	handleVariable = "QUINT_CONNECTOR_TEST_HANDLE"
	quintVariable  = "QUINT_CONNECTOR_TEST_QUINT"
	onePass        = `{"outcome":"pass","traces":[{"trace_index":0,"steps_checked":1}]}`
)

// runFakeProgram lets the test binary stand in for another program, which the environment variable names.
func runFakeProgram() {
	fake := os.Getenv(fakeVariable)
	if fake == "" || (len(os.Args) == 3 && os.Args[1] == "quint-connector-driver") {
		return
	}
	switch isVersion := os.Args[1] == "--version"; {
	case fake == "child":
		fmt.Println("noise from a child")
	case fake == "sleep":
		// This ends when the test closes the connection, or ends itself. It never closes its own side, so that the
		// test can see the end of the process.
		if connection, err := net.Dial("tcp", os.Getenv(addressVariable)); err == nil {
			connection.SetReadDeadline(time.Now().Add(30 * time.Second))
			connection.Read(make([]byte, 1))
		}
	case isVersion && fake == "old":
		fmt.Println("quint-connector 0.0.1 (Quint 0.35.0)")
	case isVersion && fake == "unknown":
		fmt.Println("usage: quint-connector")
	case isVersion && fake == "failing-version":
		fmt.Printf("quint-connector %s (Quint 0.35.0)\n", quint.Version)
		os.Exit(1)
	case isVersion:
		fmt.Printf("quint-connector %s (Quint 0.35.0)\n", quint.Version)
	case fake == "arguments":
		fmt.Fprintln(os.Stderr, strings.Join(os.Args[1:], "\n"))
		os.Exit(1)
	case fake == "much-output":
		fmt.Fprint(os.Stderr, strings.Repeat("log\n", 1<<18))
		fmt.Print(onePass, strings.Repeat(" ", 1<<20))
	default:
		fmt.Print(onePass)
	}
	os.Exit(0)
}

// recorder keeps what a helper reports about a test.
type recorder struct {
	testing.TB
	failed bool
	text   string
}

func (r *recorder) Helper()         {}
func (r *recorder) Log(args ...any) { r.text += fmt.Sprintln(args...) }

func (r *recorder) Fatal(args ...any) {
	r.failed = true
	r.Log(args...)
	runtime.Goexit()
}

func (r *recorder) Fatalf(format string, args ...any) { r.Fatal(fmt.Sprintf(format, args...)) }

// record runs a check, and returns what it reports.
func record(t *testing.T, check func(t testing.TB)) *recorder {
	log := &recorder{TB: t}
	done := make(chan struct{})
	go func() {
		defer close(done)
		check(log)
	}()
	<-done
	return log
}

// failureOf runs a check that must fail, and returns its message.
func failureOf(t *testing.T, check func(t testing.TB)) string {
	t.Helper()
	log := record(t, check)
	if !log.failed {
		t.Error("the check did not fail")
	}
	return log.text
}

// logOf runs a check that must pass, and returns its log.
func logOf(t *testing.T, check func(t testing.TB)) string {
	t.Helper()
	log := record(t, check)
	if log.failed {
		t.Errorf("the check failed: %s", log.text)
	}
	return log.text
}

func expectText(t *testing.T, got string, parts ...string) {
	t.Helper()
	for _, part := range parts {
		if !strings.Contains(got, part) {
			t.Errorf("got %q, want a text with %q", got, part)
		}
	}
}

func counterReplay(cli string) quint.ReplayFile {
	return quint.ReplayFile{
		Driver: quint.TestBinary("counter"), Traces: []string{conformance}, Options: quint.Options{CLI: cli},
	}
}

func mustPass(r quint.ReplayFile) func(testing.TB) { return func(t testing.TB) { r.MustPass(t) } }

func TestADivergenceFailsTheTest(t *testing.T) {
	t.Parallel()
	replay := quint.ReplayFile{
		Driver: quint.TestBinary("counter-broken"), Traces: []string{conformance}, Options: quint.Options{Seed: "0x51ab"},
	}
	want := "trace 0 step 3 action Increment: field count diverged: expected 0, actual 1"
	expectText(t, failureOf(t, mustPass(replay)), want+" (seed 0x51ab)")
	if got := replay.MustFail(t); got.String() != want || got.Seed != "0x51ab" {
		t.Errorf("got %q with the seed %q", got, got.Seed)
	}
}

func TestMustFailNeedsAFailureOfTheReplay(t *testing.T) {
	t.Parallel()
	expectText(t, failureOf(t, func(t testing.TB) { counterReplay("").MustFail(t) }), "passed 10 traces")
	expectText(t, failureOf(t, func(t testing.TB) { counterReplay("missing").MustFail(t) }), "Options.CLI")
}

func TestTheProgramComesFromTheFirstSetting(t *testing.T) {
	cli := os.Getenv("QUINT_CONNECTOR_CLI")
	if cli == "" {
		path, err := exec.LookPath("quint-connector")
		if err != nil {
			t.Fatal(err)
		}
		cli = path
	}
	t.Setenv("QUINT_CONNECTOR_CLI", "missing-from-variable")
	counterReplay(cli).MustPass(t)
	expectText(t, failureOf(t, mustPass(counterReplay("missing-from-option"))), "Options.CLI", "missing-from-option", "cargo install")
	expectText(t, failureOf(t, mustPass(counterReplay(""))),
		"the environment variable QUINT_CONNECTOR_CLI", "missing-from-variable", "cargo install")
	t.Setenv("QUINT_CONNECTOR_CLI", "")
	t.Setenv("PATH", filepath.Dir(cli))
	counterReplay("").MustPass(t)
	t.Setenv("PATH", "")
	expectText(t, failureOf(t, mustPass(counterReplay(""))), "on PATH", "cargo install")
}

func TestAProgramOfAnotherVersionIsRejected(t *testing.T) {
	for fake, found := range map[string]string{
		"old":             "has version 0.0.1",
		"unknown":         "does not report a version",
		"failing-version": "does not report a version",
	} {
		t.Setenv(fakeVariable, fake)
		text := failureOf(t, mustPass(counterReplay(os.Args[0])))
		expectText(t, text, found, "has version "+quint.Version, "comes from Options.CLI")
	}
}

func TestEverySettingBecomesAnArgument(t *testing.T) {
	t.Setenv(fakeVariable, "arguments")
	trace, err := filepath.Abs(conformance)
	if err != nil {
		t.Fatal(err)
	}
	text := failureOf(t, func(t testing.TB) {
		quint.Run{
			Driver: quint.Command{"d", `say "hi"`, ""}, Spec: conformance, Main: "main",
			MaxSamples: 2, MaxSteps: 3, TraceCount: 4, Quint: "q",
			Options: quint.Options{
				CLI: os.Args[0], Seed: "0x1", InitTimeout: time.Second, StepTimeout: time.Microsecond, RestartPerTrace: true,
			},
		}.MustPass(t)
	})
	want := []string{
		"run", "--spec", trace, "--main", "main", "--max-samples", "2", "--max-steps", "3", "--n-traces", "4",
		"--quint", "q", "--driver-cmd", `"d" "say "'"'"hi"'"'"" ""`, "--json", "--seed", "0x1",
		"--init-timeout-ms", "1000", "--step-timeout-ms", "1", "--restart-per-trace",
	}
	expectText(t, text, "stopped before it could replay a trace\n"+strings.Join(want, "\n")+"\n")
}

func TestMuchOutputDoesNotBlock(t *testing.T) {
	t.Setenv(fakeVariable, "much-output")
	if log := logOf(t, mustPass(counterReplay(os.Args[0]))); len(log) < 1<<20 {
		t.Errorf("got only %d bytes of the log", len(log))
	}
}

func TestTheProgramRejectsAWrongSetting(t *testing.T) {
	t.Parallel()
	replay := counterReplay("")
	replay.StepTimeout = -time.Second
	// The program ends at once here, both for its version and for the setting. That must never look like a failed start.
	for range 50 {
		expectText(t, failureOf(t, mustPass(replay)), "stopped before it could replay a trace", "step-timeout-ms")
	}
}

func TestMissingTracesAreAFailure(t *testing.T) {
	t.Parallel()
	replay := counterReplay("")
	replay.Traces = nil
	expectText(t, failureOf(t, mustPass(replay)), "no trace to replay")
	replay.Traces = []string{conformance, "missing.itf.json"}
	expectText(t, failureOf(t, mustPass(replay)), "cannot read the trace", "missing.itf.json")
	replay.Traces = []string{t.TempDir()}
	expectText(t, failureOf(t, mustPass(replay)), "stopped before it could replay a trace")
	run := quint.Run{Driver: quint.TestBinary("counter"), Spec: "missing.qnt", Main: "main"}
	expectText(t, failureOf(t, func(t testing.TB) { run.MustPass(t) }), "cannot read the specification")
}

func TestAMissingDriverIsAFailure(t *testing.T) {
	t.Parallel()
	replay := counterReplay("")
	replay.Driver = nil
	expectText(t, failureOf(t, mustPass(replay)), "has no driver")
	replay.Driver = quint.TestBinary("counters")
	expectText(t, failureOf(t, mustPass(replay)), `does not serve the driver "counters"`, "TestMain")
	replay.Driver = quint.Command{"missing-program"}
	if got := replay.MustFail(t); got.Kind != quint.DriverError || got.TraceIndex != -1 {
		t.Errorf("got %v", got)
	}
}

// The test binary would otherwise start itself without an end.
func TestAnUnknownDriverDoesNotRunTheTests(t *testing.T) {
	t.Parallel()
	output, err := exec.Command(os.Args[0], "quint-connector-driver", "unknown").CombinedOutput()
	if err == nil || string(output) != "quint-connector: ServeDrivers got no driver \"unknown\"\n" {
		t.Errorf("got %v and the output %s", err, output)
	}
}

func TestHangingReplay(t *testing.T) {
	if os.Getenv(addressVariable) == "" {
		t.Skip("TestStoppedTestStopsTheDriver runs this")
	}
	if os.Getenv(handleVariable) != "" {
		signal.Notify(make(chan os.Signal, 1), os.Interrupt)
	}
	if os.Getenv(quintVariable) != "" {
		quint.Run{Driver: quint.TestBinary("counter"), Spec: "replay_test.go", Main: "main", Quint: os.Args[0]}.MustPass(t)
	}
	quint.ReplayFile{Driver: quint.TestBinary("hang"), Traces: []string{writeTrace(t)},
		Options: quint.Options{StepTimeout: time.Hour}}.MustPass(t)
}

func TestStoppedTestStopsTheDriver(t *testing.T) { testStop(t, false) }

func TestStoppedTestStopsQuintAndLeavesNoTrace(t *testing.T) { testStop(t, true) }

// testStop stops a test while the driver hangs, or while Quint generates traces.
func testStop(t *testing.T, inQuint bool) {
	t.Parallel()
	const timeLimit, handled = "at the time limit", "SIGINT that the test handles"
	stops := map[string]os.Signal{timeLimit: nil}
	if runtime.GOOS == "windows" {
		if !inQuint {
			// Nothing can remove the traces after this.
			stops["killed"] = os.Kill
		}
	} else {
		stops["SIGINT"] = syscall.SIGINT
		stops["SIGTERM"] = syscall.SIGTERM
		stops["SIGHUP"] = syscall.SIGHUP
		stops[handled] = syscall.SIGINT
	}
	for name, stop := range stops {
		t.Run(name, func(t *testing.T) {
			t.Parallel()
			if stop != nil && signal.Ignored(stop) {
				t.Skip("the test binary inherits that the signal is ignored, for example from nohup")
			}
			listener, err := net.Listen("tcp", "127.0.0.1:0")
			if err != nil {
				t.Fatal(err)
			}
			defer listener.Close()
			limit := "60s"
			if name == timeLimit {
				limit = "12s"
			}
			test := exec.Command(os.Args[0], "-test.run=^TestHangingReplay$", "-test.timeout="+limit)
			test.Env = append(os.Environ(), addressVariable+"="+listener.Addr().String())
			if name == handled {
				test.Env = append(test.Env, handleVariable+"=1")
			}
			if inQuint {
				// The brackets are special in the pattern of a file name.
				temporary := filepath.Join(t.TempDir(), "[a] b")
				if err := os.Mkdir(temporary, 0o700); err != nil {
					t.Fatal(err)
				}
				test.Env = append(test.Env, quintVariable+"=1", "TMPDIR="+temporary, "TMP="+temporary, "TEMP="+temporary)
			}
			var output strings.Builder
			test.Stdout, test.Stderr = &output, &output
			test.WaitDelay = time.Second
			if err := test.Start(); err != nil {
				t.Fatal(err)
			}
			ended := make(chan error, 1)
			go func() {
				ended <- test.Wait()
				// The driver does not come any more.
				listener.Close()
			}()
			driver, err := listener.Accept()
			if err != nil {
				t.Fatalf("the driver did not start: %v\n%s", <-ended, &output)
			}
			defer driver.Close()
			lines := bufio.NewReader(driver)
			var traces string
			if inQuint {
				line, err := lines.ReadString('\n')
				if err != nil {
					t.Fatal(err)
				}
				traces = strings.TrimSpace(line)
				if _, err := os.Stat(traces); err != nil {
					t.Fatal(err)
				}
			}
			if stop != nil {
				if err := test.Process.Signal(stop); err != nil {
					t.Error(err)
				}
			}
			if err := <-ended; err == nil {
				t.Error("the test passed")
			}
			// The process writes nothing more, so the read ends when it ends.
			driver.SetReadDeadline(time.Now().Add(10 * time.Second))
			if _, err := lines.ReadByte(); err == nil || os.IsTimeout(err) {
				t.Errorf("the process still runs: %v", err)
			}
			if inQuint {
				if _, err := os.Stat(traces); !errors.Is(err, fs.ErrNotExist) {
					t.Errorf("the traces stay in %s: %v", traces, err)
				}
			}
			switch name {
			case timeLimit:
				expectText(t, output.String(), "--- FAIL: TestHangingReplay", "time limit of go test")
			case handled:
				expectText(t, output.String(), "--- FAIL: TestHangingReplay", `the test got the signal "interrupt"`)
				if code := test.ProcessState.ExitCode(); code != 1 {
					t.Errorf("the test must fail with the exit code 1, but it ended with %v", test.ProcessState)
				}
			case "SIGINT", "SIGTERM", "SIGHUP":
				if status := test.ProcessState.Sys().(syscall.WaitStatus); !status.Signaled() || status.Signal() != stop {
					t.Errorf("the test must end from the signal %q, but it ended with %v", stop, test.ProcessState)
				}
			}
		})
	}
}
