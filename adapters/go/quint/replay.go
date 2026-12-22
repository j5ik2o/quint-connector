// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"context"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"
	"time"
)

// Options are settings that every replay has. The zero value keeps the default of the quint-connector program.
type Options struct {
	// CLI is the path of the quint-connector program. If it is empty, the environment variable QUINT_CONNECTOR_CLI and
	// then PATH decide. The program must have the version of this library.
	CLI string
	// Seed is a hexadecimal number, for example "0x51ab". [Run] generates the traces from it. [ReplayFile] only shows
	// it in the report.
	Seed string
	// InitTimeout limits the start of the driver, and each start of a trace.
	InitTimeout time.Duration
	// StepTimeout limits each step, and the end of the driver.
	StepTimeout time.Duration
	// RestartPerTrace starts a new driver process for each trace.
	RestartPerTrace bool
}

// ReplayFile replays committed traces. This does not need Quint.
type ReplayFile struct {
	Driver Command
	// Traces are files, or directories that contain .itf.json files. A relative path starts at the working directory,
	// which is the directory of the package in a test.
	Traces []string
	Options
}

// Run generates new traces with Quint, and replays them. This needs the pinned version of Quint.
type Run struct {
	Driver Command
	// Spec is the specification, a .qnt file.
	Spec string
	// Main is the main module of the specification.
	Main string
	// MaxSamples is the number of runs that Quint simulates.
	MaxSamples int
	// MaxSteps is the largest number of steps in a trace.
	MaxSteps int
	// TraceCount is the number of traces that Quint writes.
	TraceCount int
	// Quint is the program of Quint: a path, or a name on PATH. The default is quint. On Windows, a name
	// without an extension also finds a .cmd file, such as the quint.cmd that npm installs.
	Quint string
	Options
}

// MustPass replays the traces, and fails the test at once unless the program reports a pass of at least one trace.
func (r ReplayFile) MustPass(t testing.TB) Report {
	t.Helper()
	return mustPass(t, r.replay)
}

// MustFail is for a driver that is wrong on purpose. It returns the failure that the program reports. The test fails
// at once if the replay passes, or if it could not take place, for example because the program is missing.
func (r ReplayFile) MustFail(t testing.TB) Failure {
	t.Helper()
	return mustFail(t, r.replay)
}

// MustPass works like [ReplayFile.MustPass].
func (r Run) MustPass(t testing.TB) Report {
	t.Helper()
	return mustPass(t, r.replay)
}

// MustFail works like [ReplayFile.MustFail].
func (r Run) MustFail(t testing.TB) Failure {
	t.Helper()
	return mustFail(t, r.replay)
}

type replayFunc func(ctx context.Context) (result, error)

func mustPass(t testing.TB, replay replayFunc) Report {
	t.Helper()
	outcome := mustReport(t, replay)
	if failure := outcome.failure; failure != nil {
		seed := ""
		if failure.Seed != "" {
			seed = fmt.Sprintf(" (seed %s)", failure.Seed)
		}
		t.Fatalf("%s%s", failure, seed)
	}
	return outcome.report
}

func mustFail(t testing.TB, replay replayFunc) Failure {
	t.Helper()
	outcome := mustReport(t, replay)
	if outcome.failure == nil {
		t.Fatalf("the replay passed %d traces, but it must fail", len(outcome.report.Traces))
	}
	return *outcome.failure
}

func mustReport(t testing.TB, replay replayFunc) result {
	t.Helper()
	deadline, cancel := untilDeadline(t)
	defer cancel()
	ctx, finish := untilSignal(deadline)
	defer finish()
	outcome, err := replay(ctx)
	if err != nil {
		t.Fatal(err)
	}
	// This includes the log of the driver.
	if log := strings.TrimSpace(outcome.log); log != "" {
		t.Log(log)
	}
	return outcome
}

func (r ReplayFile) replay(ctx context.Context) (result, error) {
	if len(r.Traces) == 0 {
		return result{}, errors.New("there is no trace to replay. Name at least one file or directory in the field Traces")
	}
	arguments := []string{"replay-file"}
	for _, trace := range r.Traces {
		path, err := existing(trace, "trace")
		if err != nil {
			return result{}, err
		}
		arguments = append(arguments, "--trace", path)
	}
	return replay(ctx, arguments, r.Driver, r.Options)
}

func (r Run) replay(ctx context.Context) (result, error) {
	spec, err := existing(r.Spec, "specification")
	if err != nil {
		return result{}, err
	}
	arguments := []string{"run", "--spec", spec, "--main", r.Main}
	arguments = appendNumber(arguments, "--max-samples", int64(r.MaxSamples))
	arguments = appendNumber(arguments, "--max-steps", int64(r.MaxSteps))
	arguments = appendNumber(arguments, "--n-traces", int64(r.TraceCount))
	arguments = appendText(arguments, "--quint", r.Quint)
	return replay(ctx, arguments, r.Driver, r.Options)
}

func replay(ctx context.Context, arguments []string, driver Command, options Options) (result, error) {
	if err := driver.check(); err != nil {
		return result{}, err
	}
	program, err := findProgram(options.CLI)
	if err != nil {
		return result{}, err
	}
	if err := program.requireVersion(ctx); err != nil {
		return result{}, err
	}
	arguments = append(arguments, "--driver-cmd", driver.String(), "--json")
	arguments = appendText(arguments, "--seed", options.Seed)
	arguments = appendNumber(arguments, "--init-timeout-ms", milliseconds(options.InitTimeout))
	arguments = appendNumber(arguments, "--step-timeout-ms", milliseconds(options.StepTimeout))
	if options.RestartPerTrace {
		arguments = append(arguments, "--restart-per-trace")
	}
	output, err := runProgram(ctx, program.path, arguments...)
	if err != nil {
		return result{}, err
	}
	return readReport(output)
}

// existing opens the path, so that the test cache of go test notices a change of a file in the module.
func existing(path, what string) (string, error) {
	absolute, err := filepath.Abs(path)
	if err != nil {
		return "", err
	}
	file, err := os.Open(absolute)
	if err != nil {
		return "", fmt.Errorf("cannot read the %s: %w", what, err)
	}
	return absolute, file.Close()
}

func appendText(arguments []string, option, value string) []string {
	if value == "" {
		return arguments
	}
	return append(arguments, option, value)
}

// appendNumber leaves it to the program to reject a negative number.
func appendNumber(arguments []string, option string, value int64) []string {
	if value == 0 {
		return arguments
	}
	return append(arguments, option, strconv.FormatInt(value, 10))
}

// milliseconds rounds up, because the program rejects a limit of 0.
func milliseconds(limit time.Duration) int64 {
	if limit > 0 {
		limit += time.Millisecond - 1
	}
	return limit.Milliseconds()
}
