// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint_test

import (
	"os"
	"syscall"
	"testing"
)

func init() {
	behaviours["leave-a-process-with-all-handles"] = func() error {
		os.Setenv(fakeVariable, "sleep")
		commandLine, err := syscall.UTF16PtrFromString(syscall.EscapeArg(os.Args[0]) + " -test.run=^$")
		if err != nil {
			return err
		}
		var startup syscall.StartupInfo
		var child syscall.ProcessInformation
		if err := syscall.CreateProcess(nil, commandLine, nil, nil, true, 0, nil, nil, &startup, &child); err != nil {
			return os.NewSyscallError("CreateProcess", err)
		}
		syscall.CloseHandle(child.Thread)
		return syscall.CloseHandle(child.Process)
	}
}

// C code can start a process like this. os/exec gives a child only the handles that it needs.
func TestDriverCanLeaveAProcessWithAllHandlesBehind(t *testing.T) {
	testLeftProcess(t, "leave-a-process-with-all-handles")
}
