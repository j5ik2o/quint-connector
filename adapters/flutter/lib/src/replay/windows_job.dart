// SPDX-License-Identifier: Apache-2.0 OR MIT

import 'dart:ffi';

@Native<Pointer<Void> Function(Pointer<Void>, Pointer<Void>)>(symbol: 'CreateJobObjectW')
external Pointer<Void> _createJobObject(Pointer<Void> attributes, Pointer<Void> name);

@Native<Int32 Function(Pointer<Void>, Int32, Pointer<_Limits>, Uint32)>(
  symbol: 'SetInformationJobObject',
)
external int _setInformationJobObject(
  Pointer<Void> job,
  int kind,
  Pointer<_Limits> limits,
  int size,
);

@Native<Int32 Function(Pointer<Void>, Pointer<Void>)>(symbol: 'AssignProcessToJobObject')
external int _assignProcessToJobObject(Pointer<Void> job, Pointer<Void> process);

@Native<Pointer<Void> Function(Uint32, Int32, Uint32)>(symbol: 'OpenProcess')
external Pointer<Void> _openProcess(int access, int inherit, int id);

@Native<Int32 Function(Pointer<Void>)>(symbol: 'CloseHandle')
external int _closeHandle(Pointer<Void> handle);

@Native<Pointer<_Limits> Function(Uint32, Size)>(symbol: 'LocalAlloc')
external Pointer<_Limits> _localAlloc(int flags, int size);

@Native<Pointer<Void> Function(Pointer<_Limits>)>(symbol: 'LocalFree')
external Pointer<Void> _localFree(Pointer<_Limits> memory);

const _zeroed = 0x40;
const _extendedLimitInformation = 9;
const _killOnJobClose = 0x2000;
const _terminateAndSetQuota = 0x0101;

/// JOBOBJECT_EXTENDED_LIMIT_INFORMATION. Only the flags are not zero.
final class _Limits extends Struct {
  @Int64()
  external int perProcessUserTime;
  @Int64()
  external int perJobUserTime;
  @Uint32()
  external int flags;
  @Size()
  external int minimumWorkingSet;
  @Size()
  external int maximumWorkingSet;
  @Uint32()
  external int activeProcesses;
  @UintPtr()
  external int affinity;
  @Uint32()
  external int priorityClass;
  @Uint32()
  external int schedulingClass;
  @Array(6)
  external Array<Uint64> ioCounters;
  @Array(4)
  external Array<Size> memory;
}

/// A job object of Windows. The system closes it, and kills its processes, when this
/// process ends in any way.
final class WindowsJob {
  WindowsJob._(this._job);

  final Pointer<Void> _job;

  /// Puts a process into a new job. The processes that it starts from now on are in the
  /// job too. Returns null if the system refuses, for example because the process has
  /// already ended.
  static WindowsJob? around(int processId) {
    final job = _createJobObject(nullptr, nullptr);
    if (job == nullptr) return null;
    final process = _openProcess(_terminateAndSetQuota, 0, processId);
    final succeeded =
        process != nullptr &&
        _setFlags(job, _killOnJobClose) &&
        _assignProcessToJobObject(job, process) != 0;
    if (process != nullptr) _closeHandle(process);
    if (succeeded) return WindowsJob._(job);
    _closeHandle(job);
    return null;
  }

  /// Ends the job without its processes. The core has decided which ones stay.
  void release() {
    if (_setFlags(_job, 0)) _closeHandle(_job);
  }

  static bool _setFlags(Pointer<Void> job, int flags) {
    final limits = _localAlloc(_zeroed, sizeOf<_Limits>());
    if (limits == nullptr) return false;
    limits.ref.flags = flags;
    final result = _setInformationJobObject(
      job,
      _extendedLimitInformation,
      limits,
      sizeOf<_Limits>(),
    );
    _localFree(limits);
    return result != 0;
  }
}
