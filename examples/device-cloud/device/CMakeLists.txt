cmake_minimum_required(VERSION 3.21)
project(meter LANGUAGES C)

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_EXTENSIONS OFF)
if(MSVC)
  add_compile_options(/W4)
else()
  add_compile_options(-Wall -Wextra -Wpedantic)
endif()

add_executable(meter_simulator meter.c json_line.c simulator.c)
# The generator expression stops Visual Studio from adding a directory such as Release.
set_target_properties(meter_simulator PROPERTIES
  RUNTIME_OUTPUT_DIRECTORY "$<1:${CMAKE_BINARY_DIR}>")
