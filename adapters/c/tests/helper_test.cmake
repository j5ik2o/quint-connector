# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# Checks that quint_connector_replay() fails for every answer that proves nothing.
# FAKE_CORE stands in for `quint-connector`.
cmake_minimum_required(VERSION 3.21)

# Runs a script with one call and compares the result: `pass`, or a part of the error.
function(check name expected answer cli call)
  set(script "${WORK}/${name}.cmake")
  file(WRITE "${script}" "cmake_minimum_required(VERSION 3.21)
include([==[${CMAKE_CURRENT_LIST_DIR}/../cmake/Replay.cmake]==])
set(QUINT_CONNECTOR_BASE_DIR [==[${WORK}]==])
quint_connector_replay(${call})
")
  execute_process(
    COMMAND "${CMAKE_COMMAND}" -E env "FAKE_ANSWER=${answer}" "QUINT_CONNECTOR_CLI=${cli}"
      "${CMAKE_COMMAND}" -P "${script}"
    RESULT_VARIABLE exit_code OUTPUT_VARIABLE output ERROR_VARIABLE errors)
  if(expected STREQUAL "pass")
    if(NOT exit_code STREQUAL "0")
      message(SEND_ERROR "${name}: expected a pass, but got\n${errors}")
    endif()
  else()
    # CMake breaks and indents the lines of a message.
    string(REGEX REPLACE "[ \r\n]+" " " errors "${errors}")
    string(FIND "${errors}" "${expected}" position)
    if(exit_code STREQUAL "0" OR position LESS 0)
      message(SEND_ERROR "${name}: expected `${expected}`, but got (${exit_code})\n${errors}")
    endif()
  endif()
endfunction()

set(call "DRIVER d TRACES t")
check(pass pass pass "${FAKE_CORE}" "${call}")
check(steps pass pass "${FAKE_CORE}" "${call} STEPS_CHECKED 1")
check(other_steps "the replay checked 1" pass "${FAKE_CORE}" "${call} STEPS_CHECKED 2")
# The fake core also prints the reason, so look for it in the error of the script.
check(fail "(message): driver error: broken" fail "${FAKE_CORE}" "${call}")
check(expected_failure pass fail "${FAKE_CORE}" "${call} FAILS_WITH [==[driver error: broken]==]")
check(other_failure "expected the failure" fail "${FAKE_CORE}" "${call} FAILS_WITH [==[driver error]==]")
check(pass_instead_of_failure "expected the failure" pass "${FAKE_CORE}" "${call} FAILS_WITH x")
foreach(answer
    pass-with-exit-code-1 fail-with-exit-code-0 pass-without-traces pass-without-the-key-traces
    failure-without-a-kind unknown-outcome two-reports not-json no-output)
  check(${answer} "cannot trust the report" ${answer} "${FAKE_CORE}" "${call}")
endforeach()
check(stopped "stopped before it could replay" stopped "${FAKE_CORE}" "${call}")
check(stopped_is_no_failure "stopped before it could replay" stopped "${FAKE_CORE}" "${call} FAILS_WITH x")

check(no_driver "DRIVER is missing" pass "${FAKE_CORE}" "TRACES t")
check(no_traces "give either TRACES or SPEC" pass "${FAKE_CORE}" "DRIVER d")
check(misspelled "unknown arguments" pass "${FAKE_CORE}" "STEPS 1 ${call}")
check(no_value "arguments without a value" pass "${FAKE_CORE}" "${call} SEED")
check(run_option "MAX_STEPS needs SPEC" pass "${FAKE_CORE}" "${call} MAX_STEPS 1")
check(both_results "give either STEPS_CHECKED or FAILS_WITH" pass "${FAKE_CORE}" "${call} STEPS_CHECKED 1 FAILS_WITH x")

# The fake core writes its arguments to standard error, which the test shows.
check(arguments
  "[replay-file][--trace][${WORK}/t][--seed][0x1][--init-timeout-ms][1][--step-timeout-ms][2][--restart-per-trace][--json][--driver-cmd][\"d\" \"a b\" \"\" \"it's\" \"\"'\"'\"q;\" \"$HOME\" ]"
  stopped "${FAKE_CORE}"
  "DRIVER d [==[a b]==] \"\" [==[it's]==] [==[\"q;]==] [==[$HOME]==] TRACES t SEED 0x1 INIT_TIMEOUT_MS 1 STEP_TIMEOUT_MS 2 RESTART_PER_TRACE")
check(run_arguments
  "[run][--spec][${WORK}/s.qnt][--main][m][--max-samples][1][--max-steps][2][--n-traces][3][--quint][q][--json]"
  stopped "${FAKE_CORE}" "DRIVER d SPEC s.qnt MAIN m MAX_SAMPLES 1 MAX_STEPS 2 N_TRACES 3 QUINT q")

# A CMake list joins elements after a "[" without a "]", and splits an element at a ";".
check(brackets_and_semicolons
  "[--trace][${WORK}/a[b][--trace][${WORK}/c]==]d;e][--json][--driver-cmd][\"d\" \"x[\" \"y;z\" \"]==]\" ]"
  stopped "${FAKE_CORE}" "DRIVER d [==[x[]==] [==[y;z]==] \"]==]\" TRACES [==[a[b]==] \"c]==]d;e\"")

check(relative_driver "[--driver-cmd][\"${WORK}/bin/d\" \"./x\" ]" stopped "${FAKE_CORE}" "DRIVER bin/d ./x TRACES t")

# The variable decides before PATH, and a wrong one does not fall back to PATH.
get_filename_component(suffix "${FAKE_CORE}" LAST_EXT)
if(NOT suffix STREQUAL ".exe")
  set(suffix "")
endif()
file(MAKE_DIRECTORY "${WORK}/bin")
file(COPY_FILE "${FAKE_CORE}" "${WORK}/bin/quint-connector${suffix}")
set(ENV{PATH} "${WORK}/bin")
check(on_path pass pass "" "${call}")
check(relative_variable "must be an absolute path" pass "bin/quint-connector${suffix}" "${call}")
check(wrong_variable "which is not a program" pass "${WORK}/missing" "${call}")
set(ENV{PATH} "${WORK}")
check(nowhere "cargo install" pass "" "${call}")
