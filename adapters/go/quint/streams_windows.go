// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"os"
	"syscall"
)

const (
	stdInputHandle  = ^uintptr(10 - 1)
	stdOutputHandle = ^uintptr(11 - 1)
)

// claimStandardStreams takes the pipes to the program away from the rest of the process. C code that already uses the
// standard output keeps its handle, so its output still breaks the replay.
func claimStandardStreams() (requests, replies *os.File, err error) {
	nothing, err := os.Open(os.DevNull)
	if err != nil {
		return nil, nil, err
	}
	// Windows gives a child every handle that it can inherit, unless the code that starts the child lists the handles, as
	// os/exec does. A child that outlives this process would keep the pipe of the replies open.
	for _, pipe := range []syscall.Handle{syscall.Stdin, syscall.Stdout} {
		if err := syscall.SetHandleInformation(pipe, syscall.HANDLE_FLAG_INHERIT, 0); err != nil {
			return nil, nil, os.NewSyscallError("SetHandleInformation", err)
		}
	}
	requests, replies = new(os.File), new(os.File)
	*requests, *replies = *os.Stdin, *os.Stdout
	// Other code can hold a copy of the pointers, for example a logger. The files behind them must change too.
	*os.Stdin, *os.Stdout = *nothing, *os.Stderr
	syscall.Stdin, syscall.Stdout = syscall.Handle(os.Stdin.Fd()), syscall.Stderr
	if err := setStdHandle(stdInputHandle, syscall.Stdin); err != nil {
		return nil, nil, err
	}
	return requests, replies, setStdHandle(stdOutputHandle, syscall.Stdout)
}

func setStdHandle(stream uintptr, handle syscall.Handle) error {
	succeeded, _, err := kernel32.NewProc("SetStdHandle").Call(stream, uintptr(handle))
	if succeeded == 0 {
		return os.NewSyscallError("SetStdHandle", err)
	}
	return nil
}
