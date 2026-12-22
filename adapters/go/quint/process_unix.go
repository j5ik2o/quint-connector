// SPDX-License-Identifier: Apache-2.0 OR MIT

//go:build unix

package quint

import (
	"context"
	"fmt"
	"os"
	"os/exec"
	"os/signal"
	"syscall"
)

// startTree starts the program. On SIGTERM, it kills the process groups of Quint and of the driver, and then ends.
func startTree(command *exec.Cmd) (release func(completed bool), err error) {
	command.Cancel = func() error { return command.Process.Signal(syscall.SIGTERM) }
	return func(bool) {}, command.Start()
}

// untilSignal ends when a signal would end the test binary. The function finish then sends the signal again, so that
// it still has its effect after the program has stopped.
func untilSignal(parent context.Context) (ctx context.Context, finish func()) {
	ctx, cancel := context.WithCancelCause(parent)
	signals := make(chan os.Signal, 1)
	for _, s := range []os.Signal{os.Interrupt, syscall.SIGTERM, syscall.SIGHUP} {
		if !signal.Ignored(s) {
			signal.Notify(signals, s)
		}
	}
	caught := make(chan os.Signal, 1)
	go func() {
		s, ok := <-signals
		if ok {
			cancel(fmt.Errorf("the test got the signal %q", s))
		}
		caught <- s
	}()
	return ctx, func() {
		signal.Stop(signals)
		// Nothing sends to the channel after Stop.
		close(signals)
		if s, ok := (<-caught).(syscall.Signal); ok {
			// The error of the test is enough if this fails.
			_ = syscall.Kill(os.Getpid(), s)
		}
		cancel(nil)
	}
}
