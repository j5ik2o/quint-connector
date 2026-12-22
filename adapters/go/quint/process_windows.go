// SPDX-License-Identifier: Apache-2.0 OR MIT

package quint

import (
	"context"
	"os"
	"os/exec"
	"syscall"
	"unsafe"
)

const (
	extendedLimitInformation = 9
	killOnJobClose           = 0x2000
	processSetQuota          = 0x0100
)

var (
	kernel32                 = syscall.NewLazyDLL("kernel32.dll")
	createJobObject          = kernel32.NewProc("CreateJobObjectW")
	assignProcessToJobObject = kernel32.NewProc("AssignProcessToJobObject")
	setInformationJobObject  = kernel32.NewProc("SetInformationJobObject")
	terminateJobObject       = kernel32.NewProc("TerminateJobObject")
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
		// The program can still be outside the job.
		terminateJobObject.Call(uintptr(job), 1)
		return command.Process.Kill()
	}
	if err := command.Start(); err != nil {
		return nil, err
	}
	if err := assign(job, command.Process.Pid); err != nil {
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

func assign(job syscall.Handle, pid int) error {
	process, err := syscall.OpenProcess(processSetQuota|syscall.PROCESS_TERMINATE, false, uint32(pid))
	if err != nil {
		return os.NewSyscallError("OpenProcess", err)
	}
	defer syscall.CloseHandle(process)
	if succeeded, _, err := assignProcessToJobObject.Call(uintptr(job), uintptr(process)); succeeded == 0 {
		return os.NewSyscallError("AssignProcessToJobObject", err)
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
