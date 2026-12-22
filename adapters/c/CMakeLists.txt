# SPDX-License-Identifier: Apache-2.0 OR MIT
cmake_minimum_required(VERSION 3.21)
project(quint_connector LANGUAGES C)

add_library(quint_connector STATIC src/context.c src/json.c src/session.c src/streams.c src/value.c)
add_library(quint_connector::quint_connector ALIAS quint_connector)
target_include_directories(quint_connector PUBLIC include)
target_compile_features(quint_connector PUBLIC c_std_11)
set_target_properties(quint_connector PROPERTIES C_EXTENSIONS OFF)
if(MSVC)
  target_compile_definitions(quint_connector PRIVATE _CRT_SECURE_NO_WARNINGS)
endif()

include(cmake/QuintConnector.cmake)

if(PROJECT_IS_TOP_LEVEL)
  include(CTest)
  if(BUILD_TESTING)
    add_subdirectory(tests)
  endif()
endif()
