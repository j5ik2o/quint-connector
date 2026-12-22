# SPDX-License-Identifier: Apache-2.0 OR MIT
set(CMAKE_C_EXTENSIONS OFF)
if(MSVC)
  add_compile_definitions(_CRT_SECURE_NO_WARNINGS)
  add_compile_options(/W4 /utf-8)
  target_compile_options(quint_connector PRIVATE /W4)
else()
  add_compile_options(-Wall -Wextra -Wpedantic -Wconversion -Wshadow -Wstrict-prototypes)
  target_compile_options(quint_connector PRIVATE -Wall -Wextra -Wpedantic -Wconversion -Wshadow -Wstrict-prototypes)
endif()

function(add_test_program name)
  add_executable(${name} ${ARGN})
  target_link_libraries(${name} PRIVATE quint_connector::quint_connector)
endfunction()

add_test_program(session_test session_test.c)
target_include_directories(session_test PRIVATE ../src)
add_test(NAME session COMMAND session_test)

add_test_program(counter_driver counter_driver.c)
add_test_program(values_driver values_driver.c)
add_test_program(noisy_driver noisy_driver.c)
add_executable(fake_core fake_core.c)

set(conformance "${CMAKE_CURRENT_SOURCE_DIR}/../../../spec/conformance")
add_test(NAME conformance_counter
  COMMAND "${CMAKE_COMMAND}" "-DSUITE=${conformance}" "-DDRIVER=$<TARGET_FILE:counter_driver>"
    -P "${CMAKE_CURRENT_SOURCE_DIR}/conformance.cmake")
add_test(NAME conformance_values
  COMMAND "${CMAKE_COMMAND}" "-DSUITE=${conformance}/values" "-DDRIVER=$<TARGET_FILE:values_driver>"
    -P "${CMAKE_CURRENT_SOURCE_DIR}/conformance.cmake")

quint_connector_add_test(NAME standard_streams
  DRIVER noisy_driver
  TRACES noisy.itf.json
  STEPS_CHECKED 2)
if(NOT WIN32)
  add_test_program(signal_driver signal_driver.c)
  quint_connector_add_test(NAME interrupted_streams
    DRIVER signal_driver
    TRACES noisy.itf.json
    STEPS_CHECKED 2)
endif()
quint_connector_add_test(NAME restart_per_trace
  DRIVER counter_driver
  TRACES "${conformance}/counter_0.itf.json" "${conformance}/counter_1.itf.json"
  RESTART_PER_TRACE
  STEPS_CHECKED 10 10)
quint_connector_add_test(NAME step_timeout
  DRIVER counter_driver --hang
  TRACES "${conformance}/counter_0.itf.json"
  STEP_TIMEOUT_MS 500
  FAILS_WITH "trace 0 step 1 action Decrement: driver error: timeout after 500 ms")

add_test(NAME test_helper
  COMMAND "${CMAKE_COMMAND}" "-DFAKE_CORE=$<TARGET_FILE:fake_core>" "-DWORK=${CMAKE_CURRENT_BINARY_DIR}/helper"
    -P "${CMAKE_CURRENT_SOURCE_DIR}/helper_test.cmake")

option(QUINT_CONNECTOR_TEST_QUINT "Also test the generation of new traces, which needs Quint" OFF)
if(QUINT_CONNECTOR_TEST_QUINT)
  quint_connector_add_test(NAME new_traces
    DRIVER counter_driver
    SPEC ../../../spec/counter.qnt
    MAIN counter
    SEED 0x51ab
    MAX_SAMPLES 10
    MAX_STEPS 10
    N_TRACES 2
    STEPS_CHECKED 10 10)
endif()
