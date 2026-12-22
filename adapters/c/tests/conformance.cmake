# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# Checks one suite of spec/conformance/ against its expected.json. SUITE is the
# directory, and DRIVER is the driver program.
cmake_minimum_required(VERSION 3.21)
include("${CMAKE_CURRENT_LIST_DIR}/../cmake/Replay.cmake")

function(require_equal what expected actual)
  string(JSON equal EQUAL "${expected}" "${actual}")
  if(NOT equal)
    message(FATAL_ERROR "${what}: expected\n${expected}\nbut got\n${actual}")
  endif()
endfunction()

file(READ "${SUITE}/expected.json" suite)

# A field that the driver does not declare would never be compared.
execute_process(
  COMMAND "${DRIVER}" INPUT_FILE "${CMAKE_CURRENT_LIST_DIR}/hello_and_shutdown.jsonl"
  OUTPUT_VARIABLE replies RESULT_VARIABLE exit_code)
string(FIND "${replies}" "\n" end)
string(SUBSTRING "${replies}" 0 ${end} hello)
string(SUBSTRING "${replies}" ${end} -1 shutdown)
if(NOT exit_code STREQUAL "0" OR NOT shutdown STREQUAL "\n{\"ok\": true}\n")
  message(FATAL_ERROR "wrong answers (${exit_code}):\n${replies}")
endif()
foreach(key compare_fields known_actions)
  string(JSON expected GET "${suite}" ${key})
  string(JSON actual GET "${hello}" ${key})
  require_equal("${key}" "${expected}" "${actual}")
endforeach()

# The core has stopped if the input ends without shutdown.
execute_process(
  COMMAND "${DRIVER}" INPUT_FILE "${CMAKE_CURRENT_LIST_DIR}/hello.jsonl" OUTPUT_QUIET ERROR_QUIET RESULT_VARIABLE exit_code)
if(NOT exit_code STREQUAL "1")
  message(FATAL_ERROR "expected the exit code 1 without shutdown, but got ${exit_code}")
endif()

string(JSON count LENGTH "${suite}" traces)
math(EXPR last "${count} - 1")
foreach(i RANGE ${last})
  string(JSON trace GET "${suite}" traces ${i})
  string(JSON file GET "${trace}" file)

  quint_connector_replay(DRIVER "${DRIVER}" TRACES "${SUITE}/${file}" REPORT report)
  string(JSON steps GET "${trace}" correct steps_checked)
  require_equal("${file}" "{\"outcome\": \"pass\", \"traces\": [{\"trace_index\": 0, \"steps_checked\": ${steps}}]}" "${report}")

  # Each file is a run of its own, so every run reports trace_index 0.
  quint_connector_replay(DRIVER "${DRIVER}" --broken TRACES "${SUITE}/${file}" REPORT report)
  string(JSON failure GET "${trace}" broken)
  string(JSON outcome GET "${failure}" outcome)
  string(JSON failure REMOVE "${failure}" outcome)
  string(JSON failure SET "${failure}" trace_index 0)
  require_equal("${file} --broken" "{\"outcome\": \"${outcome}\", \"failure\": ${failure}}" "${report}")
endforeach()
message(STATUS "${count} traces have the recorded results")
