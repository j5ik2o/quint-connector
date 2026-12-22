cmake_minimum_required(VERSION 3.21)
project(warehouse LANGUAGES C)

# Change these two paths when you copy this project.
set(QUINT_CONNECTOR_SOURCE "${CMAKE_CURRENT_SOURCE_DIR}/../../adapters/c")
set(TRACES "${CMAKE_CURRENT_SOURCE_DIR}/../inventory/traces")

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_EXTENSIONS OFF)
if(MSVC)
  add_compile_options(/W4)
else()
  add_compile_options(-Wall -Wextra -Wpedantic)
endif()

# Your code. It does not use quint-connector.
add_library(inventory STATIC src/inventory.c)
target_include_directories(inventory PUBLIC src)

include(CTest)
if(BUILD_TESTING)
  add_subdirectory("${QUINT_CONNECTOR_SOURCE}" quint_connector EXCLUDE_FROM_ALL)

  add_executable(inventory_driver tests/inventory_driver.c tests/broken_cancel.c)
  target_link_libraries(inventory_driver PRIVATE inventory quint_connector::quint_connector)

  # A replay proves nothing about traces that are not there, so the test also
  # expects three traces with 20 steps each.
  quint_connector_add_test(NAME inventory_follows_the_specification
    DRIVER inventory_driver
    TRACES "${TRACES}"
    STEPS_CHECKED 20 20 20)

  quint_connector_add_test(NAME cancelling_twice_is_caught
    DRIVER inventory_driver --broken-cancel
    TRACES "${TRACES}"
    FAILS_WITH "trace 0 step 15 action Cancel: field available diverged: expected Map(\"keyboard\" -> 3, \"mouse\" -> 8), actual Map(\"keyboard\" -> 3, \"mouse\" -> 9)")
endif()
