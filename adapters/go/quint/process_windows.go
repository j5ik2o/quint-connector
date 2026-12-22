// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"context"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"syscall"
	"time"
	"unsafe"
)

const (
	extendedLimitInformation = 9
	killOnJobClose           = 0x2000
	createSuspended          = 0x0004
	processSetQuota          = 0x0100
	processSuspendResume     = 0x0800
)

var (
	kernel32                 = syscall.NewLazyDLL("kernel32.dll")
	createJobObject          = kernel32.NewProc("CreateJobObjectW")
	assignProcessToJobObject = kernel32.NewProc("AssignProcessToJobObject")
	setInformationJobObject  = kernel32.NewProc("SetInformationJobObject")
	terminateJobObject       = kernel32.NewProc("TerminateJobObject")
	// ResumeThread needs the handle of the first thread, which os/exec closes.
	ntResumeProcess = syscall.NewLazyDLL("ntdll.dll").NewProc("NtResumeProcess")
)

// jobLimits is JOBOBJECT_EXTENDED_LIMIT_INFORMATION.
type jobLimits struct {
	perProcessUserTime, perJobUserTime   int64
	flags                                uint32
	minimumWorkingSet, maximumWorkingSet uintptr
	activeProcesses                      uint32
	affinity                             uintptr
	priorityClass, schedulingClass       uint32
	ioCounters                           [6]uint64
	processMemory, jobMemory             uintptr
	peakProcessMemory, peakJobMemory     uintptr
}

// startTree starts the program in a job object, because Windows has no signal that lets the program stop the driver
// itself. Windows closes the job, and kills its processes, also when the test binary ends in any way.
func startTree(command *exec.Cmd) (release func(completed bool), err error) {
	created, _, err := createJobObject.Call(0, 0)
	if created == 0 {
		return nil, os.NewSyscallError("CreateJobObject", err)
	}
	job := syscall.Handle(created)
	defer func() {
		if err != nil {
			syscall.CloseHandle(job)
		}
	}()
	if err := setJobFlags(job, killOnJobClose); err != nil {
		return nil, err
	}
	command.Cancel = func() error {
		// The program can still be outside the job, and suspended.
		terminateJobObject.Call(uintptr(job), 1)
		err := command.Process.Kill()
		removeTracesOf(command.Process.Pid)
		return err
	}
	// A program that runs before it is in the job can end first, or start the driver outside the job.
	command.SysProcAttr = &syscall.SysProcAttr{CreationFlags: createSuspended}
	if err := command.Start(); err != nil {
		return nil, err
	}
	if err := resumeIn(job, command.Process.Pid); err != nil {
		command.Process.Kill()
		command.Wait()
		return nil, err
	}
	return func(completed bool) {
		if completed {
			// The program decides which processes of the driver stay.
			setJobFlags(job, 0)
		}
		syscall.CloseHandle(job)
	}, nil
}

// removeTracesOf removes the traces that Quint was generating for a program that was just killed. The program names
// their directory after its process ID.
func removeTracesOf(pid int) {
	// All at once, because Windows can give the ID to another process later. TempDir looks at TMP first, like the
	// program.
	entries, err := os.ReadDir(os.TempDir())
	for _, entry := range entries {
		if strings.HasPrefix(entry.Name(), fmt.Sprintf("quint-connector-%d-", pid)) {
			err = errors.Join(err, removeAll(filepath.Join(os.TempDir(), entry.Name())))
		}
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, "quint-connector: cannot remove the generated traces:", err)
	}
}

// removeAll tries again for 2 seconds, because Windows can need a moment to close the files of a killed process.
func removeAll(directory string) error {
	for attempt := 1; ; attempt++ {
		err := os.RemoveAll(directory)
		if err == nil || attempt == 20 {
			return err
		}
		time.Sleep(100 * time.Millisecond)
	}
}

// resumeIn puts the suspended process in the job, and then lets it run.
func resumeIn(job syscall.Handle, pid int) error {
	process, err := syscall.OpenProcess(processSetQuota|processSuspendResume|syscall.PROCESS_TERMINATE, false, uint32(pid))
	if err != nil {
		return os.NewSyscallError("OpenProcess", err)
	}
	defer syscall.CloseHandle(process)
	if succeeded, _, err := assignProcessToJobObject.Call(uintptr(job), uintptr(process)); succeeded == 0 {
		return os.NewSyscallError("AssignProcessToJobObject", err)
	}
	if status, _, _ := ntResumeProcess.Call(uintptr(process)); status != 0 {
		return fmt.Errorf("NtResumeProcess: status %#x", uint32(status))
	}
	return nil
}

func setJobFlags(job syscall.Handle, flags uint32) error {
	limits := jobLimits{flags: flags}
	succeeded, _, err := setInformationJobObject.Call(uintptr(job), extendedLimitInformation,
		uintptr(unsafe.Pointer(&limits)), unsafe.Sizeof(limits))
	if succeeded == 0 {
		return os.NewSyscallError("SetInformationJobObject", err)
	}
	return nil
}

// untilSignal does nothing. If Ctrl+C ends the test binary, Windows closes the job.
func untilSignal(parent context.Context) (ctx context.Context, finish func()) {
	return parent, func() {}
}
