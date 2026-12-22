// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"os/exec"
	"testing"
	"time"
)

// grace is the time that the program has to stop itself and the driver, and that a signal has to end the test binary.
const grace = 5 * time.Second

type programResult struct {
	// exitCode is -1 if a signal ended the program.
	exitCode       int
	stdout, stderr string
}

// runProgram runs the program to its end. When ctx is done, it stops the program, Quint, and the driver.
func runProgram(ctx context.Context, path string, arguments ...string) (programResult, error) {
	var stdout, stderr bytes.Buffer
	command := exec.CommandContext(ctx, path, arguments...)
	command.Stdout, command.Stderr = &stdout, &stderr
	// A process that the driver left behind on purpose can hold standard error open.
	command.WaitDelay = grace
	release, err := startTree(command)
	if err != nil {
		return programResult{}, fmt.Errorf("cannot start %s: %w", path, err)
	}
	err = command.Wait()
	release(ctx.Err() == nil)
	if ctx.Err() != nil {
		return programResult{}, fmt.Errorf("quint-connector was stopped: %w\n%s", context.Cause(ctx), stderr.String())
	}
	var exit *exec.ExitError
	if err != nil && !errors.As(err, &exit) && !errors.Is(err, exec.ErrWaitDelay) {
		return programResult{}, fmt.Errorf("cannot run %s: %w", path, err)
	}
	return programResult{command.ProcessState.ExitCode(), stdout.String(), stderr.String()}, nil
}

// untilDeadline ends before the time limit of go test. At that limit the test binary panics, and a process that it
// started would go on.
func untilDeadline(t testing.TB) (context.Context, context.CancelFunc) {
	if limited, ok := t.(interface{ Deadline() (time.Time, bool) }); ok {
		if deadline, ok := limited.Deadline(); ok {
			remaining := time.Until(deadline)
			return context.WithTimeoutCause(context.Background(), remaining-min(remaining/4, 2*grace),
				errors.New("the time limit of go test is near. The flag -timeout changes it"))
		}
	}
	return context.WithCancel(context.Background())
}
