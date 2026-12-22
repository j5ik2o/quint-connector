/* SPDX-License-Identifier: Apache-2.0 OR MIT */
#ifndef _WIN32
#define _POSIX_C_SOURCE 200809L
#endif

#include "internal.h"

#include <fcntl.h>

#ifdef _WIN32

#include <io.h>
#include <windows.h>

/* Opens a copy of a standard stream that child processes do not inherit. */
static FILE *open_private(int descriptor, int flags, const char *mode) {
  HANDLE process = GetCurrentProcess();
  HANDLE copy;
  if (!DuplicateHandle(process, (HANDLE)_get_osfhandle(descriptor), process, &copy, 0, FALSE, DUPLICATE_SAME_ACCESS)) {
    return NULL;
  }
  int private_descriptor = _open_osfhandle((intptr_t)copy, flags | _O_BINARY | _O_NOINHERIT);
  return private_descriptor < 0 ? NULL : _fdopen(private_descriptor, mode);
}

static bool replace(int source, int target, DWORD standard_handle) {
  /* The C runtime updates the standard handle only in a console program. */
  return _dup2(source, target) == 0 && SetStdHandle(standard_handle, (HANDLE)_get_osfhandle(target));
}

bool qc_claim_streams(FILE **requests, FILE **replies) {
  *requests = open_private(0, _O_RDONLY, "rb");
  *replies = open_private(1, 0, "wb");
  int nothing = _open("NUL", _O_RDONLY);
  return *requests != NULL && *replies != NULL && nothing >= 0 && replace(nothing, 0, STD_INPUT_HANDLE)
         && replace(2, 1, STD_OUTPUT_HANDLE) && _close(nothing) == 0;
}

#else

#include <unistd.h>

/* Opens a copy of a standard stream that programs started by this process do not inherit. */
static FILE *open_private(int descriptor, const char *mode) {
  int copy = fcntl(descriptor, F_DUPFD_CLOEXEC, 3);
  return copy < 0 ? NULL : fdopen(copy, mode);
}

bool qc_claim_streams(FILE **requests, FILE **replies) {
  *requests = open_private(0, "r");
  *replies = open_private(1, "w");
  /* Without a buffer, the result of fwrite() is exact when a signal interrupts it. Each reply is one call. */
  if (*replies != NULL && setvbuf(*replies, NULL, _IONBF, 0) != 0) {
    return false;
  }
  int nothing = open("/dev/null", O_RDONLY);
  return *requests != NULL && *replies != NULL && nothing >= 0 && dup2(nothing, 0) == 0 && dup2(2, 1) == 1
         && close(nothing) == 0;
}

#endif
