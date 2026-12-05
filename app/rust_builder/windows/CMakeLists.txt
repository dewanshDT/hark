cmake_minimum_required(VERSION 3.14)
set(PROJECT_NAME "hark_ffi")
project(${PROJECT_NAME} LANGUAGES CXX)

include("../cargokit/cmake/cargokit.cmake")

# Flutter reaches this plugin through a symlink, so resolve it before climbing to the repo root.
get_filename_component(HARK_PLUGIN_DIR "${CMAKE_CURRENT_LIST_DIR}" REALPATH)
apply_cargokit(${PROJECT_NAME} "${HARK_PLUGIN_DIR}/../../../crates/hark-ffi" hark_ffi "")

set(hark_ffi_bundled_libraries
  "${${PROJECT_NAME}_cargokit_lib}"
  PARENT_SCOPE
)
