# SPDX-License-Identifier: Apache-2.0 OR MIT
include_guard(GLOBAL)

set(QUINT_CONNECTOR_REPLAY_SCRIPT "${CMAKE_CURRENT_LIST_DIR}/Replay.cmake" CACHE INTERNAL "")

# Adds a CTest test that replays traces against a driver with `quint-connector`.
#
#   quint_connector_add_test(
#     NAME <test>
#     DRIVER <target or program> [<argument>...]
#     TRACES <file or directory>...
#     [STEPS_CHECKED <number>... | FAILS_WITH <message>]
#     [SEED <0x...>] [INIT_TIMEOUT_MS <n>] [STEP_TIMEOUT_MS <n>] [RESTART_PER_TRACE])
#
# The README explains the arguments, and the form that generates new traces. The
# test itself is a call of quint_connector_replay() in a script, so that it looks
# for `quint-connector` when it runs.
function(quint_connector_add_test)
  set(name "")
  set(call "")
  set(previous "")
  math(EXPR last "${ARGC} - 1")
  foreach(i RANGE ${last})
    set(argument "${ARGV${i}}")
    if(previous STREQUAL "NAME")
      set(name "${argument}")
    elseif(NOT argument STREQUAL "NAME")
      if(previous STREQUAL "DRIVER" AND TARGET "${argument}")
        set(argument "$<TARGET_FILE:${argument}>")
      endif()
      string(APPEND call "  [==[${argument}]==]\n")
    endif()
    set(previous "${argument}")
  endforeach()
  if(name STREQUAL "")
    message(FATAL_ERROR "quint_connector_add_test needs a NAME")
  endif()

  # A test name can have characters that a file name cannot.
  string(SHA256 file "${name}")
  set(script "${CMAKE_CURRENT_BINARY_DIR}/quint_connector_tests/$<CONFIG>/${file}.cmake")
  file(GENERATE OUTPUT "${script}" CONTENT
"cmake_minimum_required(VERSION 3.21)
include([==[${QUINT_CONNECTOR_REPLAY_SCRIPT}]==])
set(QUINT_CONNECTOR_BASE_DIR [==[${CMAKE_CURRENT_SOURCE_DIR}]==])
quint_connector_replay(
${call})
")
  add_test(NAME "${name}" COMMAND "${CMAKE_COMMAND}" -P "${script}")
endfunction()
