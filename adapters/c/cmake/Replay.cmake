# SPDX-License-Identifier: Apache-2.0 OR MIT
#
# Runs `quint-connector` in a CMake script. See QuintConnector.cmake.
cmake_policy(VERSION 3.21...3.31)

# A setting that names no program is an error. It never falls back to PATH.
function(_quint_connector_find result)
  set(how_to_fix "Install it with
  cargo install --git https://github.com/j5ik2o/quint-connector quint-connector-cli
and put it on PATH, or set the environment variable QUINT_CONNECTOR_CLI to its absolute path.")
  set(setting "$ENV{QUINT_CONNECTOR_CLI}")
  if(NOT setting STREQUAL "")
    # CTest runs the test in a build directory, where a relative path means something else.
    if(NOT IS_ABSOLUTE "${setting}")
      message(FATAL_ERROR "QUINT_CONNECTOR_CLI must be an absolute path, not ${setting}")
    endif()
    file(TO_CMAKE_PATH "${setting}" program)
    if(NOT EXISTS "${program}" OR IS_DIRECTORY "${program}")
      message(FATAL_ERROR "QUINT_CONNECTOR_CLI names ${program}, which is not a program. ${how_to_fix}")
    endif()
  else()
    find_program(program quint-connector PATHS ENV PATH NO_DEFAULT_PATH NO_CACHE)
    if(NOT program)
      message(FATAL_ERROR "cannot find quint-connector. ${how_to_fix}")
    endif()
  endif()
  set(${result} "${program}" PARENT_SCOPE)
endfunction()

# Quotes one argument for --driver-cmd (spec/sidecar-protocol.md section 7).
# There is no escape character, but quoted parts that touch form one argument.
function(_quint_connector_quote result argument)
  string(REPLACE "\"" "\"'\"'\"" argument "${argument}")
  set(${result} "\"${argument}\"" PARENT_SCOPE)
endfunction()

# A CMake list joins elements after a `[` without a `]`, and it splits an element
# at a `;`. Control characters stand in for these three characters in a list.
string(ASCII 1 _QUINT_CONNECTOR_OPEN)
string(ASCII 2 _QUINT_CONNECTOR_CLOSE)
string(ASCII 3 _QUINT_CONNECTOR_SEMICOLON)

function(_quint_connector_hide result text)
  string(REPLACE "[" "${_QUINT_CONNECTOR_OPEN}" text "${text}")
  string(REPLACE "]" "${_QUINT_CONNECTOR_CLOSE}" text "${text}")
  string(REPLACE ";" "${_QUINT_CONNECTOR_SEMICOLON}" text "${text}")
  set(${result} "${text}" PARENT_SCOPE)
endfunction()

function(_quint_connector_show result text)
  string(REPLACE "${_QUINT_CONNECTOR_OPEN}" "[" text "${text}")
  string(REPLACE "${_QUINT_CONNECTOR_CLOSE}" "]" text "${text}")
  string(REPLACE "${_QUINT_CONNECTOR_SEMICOLON}" ";" text "${text}")
  set(${result} "${text}" PARENT_SCOPE)
endfunction()

# Appends arguments to `command` of the caller. It is text, not a list, and refers
# to a variable for each argument, so that every character is safe there.
function(_quint_connector_append)
  set(text "${command}")
  math(EXPR last "${ARGC} - 1")
  foreach(i RANGE ${last})
    string(LENGTH "${text}" position)
    set(command_${position} "${ARGV${i}}" PARENT_SCOPE)
    string(APPEND text " \"\${command_${position}}\"")
  endforeach()
  set(command "${text}" PARENT_SCOPE)
endfunction()

# A macro, so that it shows the variables of its caller.
macro(_quint_connector_distrust problem)
  message(FATAL_ERROR "cannot trust the report of ${program} (${exit_code}): ${problem}\nStandard output:\n${output}")
endmacro()

# Takes the arguments of quint_connector_add_test(), without NAME. Ends the script
# with an error unless the replay has the expected result. `REPORT <variable>`
# returns the JSON report of a pass or a failure instead, without judging it.
function(quint_connector_replay)
  if(ARGC GREATER 0)
    math(EXPR last "${ARGC} - 1")
    foreach(i RANGE ${last})
      _quint_connector_hide(ARGV${i} "${ARGV${i}}")
    endforeach()
  endif()
  cmake_parse_arguments(PARSE_ARGV 0 arg
    "RESTART_PER_TRACE"
    "SPEC;MAIN;MAX_SAMPLES;MAX_STEPS;N_TRACES;QUINT;SEED;INIT_TIMEOUT_MS;STEP_TIMEOUT_MS;FAILS_WITH;REPORT"
    "DRIVER;TRACES;STEPS_CHECKED")
  # DRIVER and TRACES are lists. Each of their elements is shown later.
  foreach(name UNPARSED_ARGUMENTS SPEC MAIN MAX_SAMPLES MAX_STEPS N_TRACES QUINT SEED INIT_TIMEOUT_MS STEP_TIMEOUT_MS
      FAILS_WITH)
    if(DEFINED arg_${name})
      _quint_connector_show(arg_${name} "${arg_${name}}")
    endif()
  endforeach()
  if(DEFINED arg_UNPARSED_ARGUMENTS OR DEFINED arg_KEYWORDS_MISSING_VALUES)
    message(FATAL_ERROR
      "unknown arguments: ${arg_UNPARSED_ARGUMENTS}; arguments without a value: ${arg_KEYWORDS_MISSING_VALUES}")
  endif()
  if(NOT DEFINED arg_DRIVER)
    message(FATAL_ERROR "DRIVER is missing")
  endif()
  if(DEFINED arg_FAILS_WITH AND DEFINED arg_STEPS_CHECKED)
    message(FATAL_ERROR "give either STEPS_CHECKED or FAILS_WITH")
  endif()

  set(command "")
  if(DEFINED arg_TRACES AND NOT DEFINED arg_SPEC)
    _quint_connector_append(replay-file)
    foreach(trace IN LISTS arg_TRACES)
      _quint_connector_show(trace "${trace}")
      get_filename_component(trace "${trace}" ABSOLUTE BASE_DIR "${QUINT_CONNECTOR_BASE_DIR}")
      _quint_connector_append(--trace "${trace}")
    endforeach()
    foreach(option MAIN MAX_SAMPLES MAX_STEPS N_TRACES QUINT)
      if(DEFINED arg_${option})
        message(FATAL_ERROR "${option} needs SPEC")
      endif()
    endforeach()
  elseif(DEFINED arg_SPEC AND NOT DEFINED arg_TRACES)
    get_filename_component(spec "${arg_SPEC}" ABSOLUTE BASE_DIR "${QUINT_CONNECTOR_BASE_DIR}")
    _quint_connector_append(run --spec "${spec}")
  else()
    message(FATAL_ERROR "give either TRACES or SPEC")
  endif()
  foreach(option MAIN MAX_SAMPLES MAX_STEPS N_TRACES QUINT SEED INIT_TIMEOUT_MS STEP_TIMEOUT_MS)
    if(DEFINED arg_${option})
      string(TOLOWER "--${option}" flag)
      string(REPLACE "_" "-" flag "${flag}")
      _quint_connector_append("${flag}" "${arg_${option}}")
    endif()
  endforeach()
  if(arg_RESTART_PER_TRACE)
    _quint_connector_append(--restart-per-trace)
  endif()

  set(driver_command "")
  foreach(argument IN LISTS arg_DRIVER)
    _quint_connector_show(argument "${argument}")
    # The first one is the program. A name without a separator is on PATH.
    if(driver_command STREQUAL "" AND argument MATCHES "[/\\]")
      get_filename_component(argument "${argument}" ABSOLUTE BASE_DIR "${QUINT_CONNECTOR_BASE_DIR}")
    endif()
    _quint_connector_quote(quoted "${argument}")
    string(APPEND driver_command "${quoted} ")
  endforeach()

  _quint_connector_find(program)
  _quint_connector_append(--json --driver-cmd "${driver_command}")
  cmake_language(EVAL CODE "
    execute_process(
      COMMAND \"\${program}\"${command}
      RESULT_VARIABLE exit_code
      OUTPUT_VARIABLE output
      ERROR_VARIABLE errors
      ECHO_ERROR_VARIABLE)")

  if(output STREQUAL "" AND NOT exit_code STREQUAL "0")
    message(FATAL_ERROR "quint-connector stopped before it could replay a trace (${exit_code}). See its message above.")
  endif()
  # One JSON object on one line. string(JSON) alone ignores text after the object.
  string(FIND "${output}" "\n" line_end)
  string(LENGTH "${output}" length)
  math(EXPR expected_length "${line_end} + 1")
  string(JSON outcome ERROR_VARIABLE json_error GET "${output}" outcome)
  if(json_error OR NOT length EQUAL expected_length)
    _quint_connector_distrust("${json_error}")
  endif()
  if(outcome STREQUAL "pass" AND exit_code STREQUAL "0")
    string(JSON count ERROR_VARIABLE json_error LENGTH "${output}" traces)
    if(json_error OR count LESS 1)
      _quint_connector_distrust("a pass without a trace")
    endif()
  elseif(outcome STREQUAL "fail" AND exit_code MATCHES "^[1-9][0-9]*$")
    string(JSON kind ERROR_VARIABLE json_error GET "${output}" failure kind)
    set(prefix "quint-connector: FAILED: ")
    string(FIND "${errors}" "${prefix}" start REVERSE)
    if(json_error OR start LESS 0)
      _quint_connector_distrust("a failure without a kind or a message")
    endif()
    string(LENGTH "${prefix}" prefix_length)
    math(EXPR start "${start} + ${prefix_length}")
    string(SUBSTRING "${errors}" ${start} -1 failure)
    string(REGEX REPLACE "\r?\n.*" "" failure "${failure}")
  else()
    _quint_connector_distrust("the outcome '${outcome}' does not go with the exit code")
  endif()

  if(DEFINED arg_REPORT)
    set(${arg_REPORT} "${output}" PARENT_SCOPE)
  elseif(DEFINED arg_FAILS_WITH)
    if(outcome STREQUAL "pass" OR NOT failure STREQUAL arg_FAILS_WITH)
      message(FATAL_ERROR "expected the failure\n${arg_FAILS_WITH}\nbut the result is\n${output}")
    endif()
  elseif(outcome STREQUAL "fail")
    message(FATAL_ERROR "${failure}")
  elseif(DEFINED arg_STEPS_CHECKED)
    set(steps_checked "")
    math(EXPR last "${count} - 1")
    foreach(i RANGE ${last})
      string(JSON steps GET "${output}" traces ${i} steps_checked)
      list(APPEND steps_checked ${steps})
    endforeach()
    if(NOT steps_checked STREQUAL arg_STEPS_CHECKED)
      message(FATAL_ERROR "expected the steps ${arg_STEPS_CHECKED}, but the replay checked ${steps_checked}")
    endif()
  endif()
endfunction()
