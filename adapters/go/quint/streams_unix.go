// SPDX-License-Identifier: Apache-2.0 OR MIT

//go:build unix

package quint

import (
	"os"
	"syscall"
)

// claimStandardStreams takes the pipes to the program away from the rest of the process. It changes the descriptors,
// so this also covers C code and child processes.
func claimStandardStreams() (requests, replies *os.File, err error) {
	nothing, err := os.Open(os.DevNull)
	if err != nil {
		return nil, nil, err
	}
	defer nothing.Close()
	if requests, err = privateCopy(0, "requests"); err != nil {
		return nil, nil, err
	}
	if replies, err = privateCopy(1, "replies"); err != nil {
		return nil, nil, err
	}
	if err = redirect(int(nothing.Fd()), 0); err != nil {
		return nil, nil, err
	}
	return requests, replies, redirect(2, 1)
}

// privateCopy duplicates a descriptor. Child processes do not inherit the copy.
func privateCopy(descriptor int, name string) (*os.File, error) {
	syscall.ForkLock.RLock()
	defer syscall.ForkLock.RUnlock()
	duplicate, err := syscall.Dup(descriptor)
	if err != nil {
		return nil, os.NewSyscallError("dup", err)
	}
	syscall.CloseOnExec(duplicate)
	return os.NewFile(uintptr(duplicate), name), nil
}
