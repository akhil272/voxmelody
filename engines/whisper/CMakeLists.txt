cmake_minimum_required(VERSION 3.24...3.28)
project(voxmelody-whisper LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
# No Visual C++ runtime install is required on the user's computer.
set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded")
set(CMAKE_RUNTIME_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/bin)
set(CMAKE_LIBRARY_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/bin)

# Portable builds: never tune for the build machine.
set(GGML_NATIVE OFF CACHE BOOL "" FORCE)
set(GGML_OPENMP OFF CACHE BOOL "" FORCE)
set(GGML_CCACHE OFF CACHE BOOL "" FORCE)
set(WHISPER_BUILD_TESTS OFF CACHE BOOL "" FORCE)
set(WHISPER_BUILD_EXAMPLES OFF CACHE BOOL "" FORCE)
set(WHISPER_BUILD_SERVER OFF CACHE BOOL "" FORCE)
if(WIN32)
  # Backends load at runtime, so a PC without Vulkan still starts and each CPU gets its best variant.
  set(BUILD_SHARED_LIBS ON CACHE BOOL "" FORCE)
  set(GGML_BACKEND_DL ON CACHE BOOL "" FORCE)
  set(GGML_CPU_ALL_VARIANTS ON CACHE BOOL "" FORCE)
  set(GGML_VULKAN ON CACHE BOOL "" FORCE)
elseif(APPLE)
  set(BUILD_SHARED_LIBS OFF CACHE BOOL "" FORCE)
  set(GGML_METAL ON CACHE BOOL "" FORCE)
  set(GGML_METAL_EMBED_LIBRARY ON CACHE BOOL "" FORCE)
endif()

include(FetchContent)
FetchContent_Declare(
  whispercpp
  GIT_REPOSITORY https://github.com/ggml-org/whisper.cpp.git
  GIT_TAG 96ec4d9823e9d0211944172da35f9f29134af990
)
FetchContent_Declare(
  yyjson
  GIT_REPOSITORY https://github.com/ibireme/yyjson.git
  GIT_TAG 8b4a38dc994a110abaec8a400615567bd996105f
  SOURCE_SUBDIR none
)
FetchContent_MakeAvailable(whispercpp yyjson)

add_executable(voxmelody-whisper src/main.cpp ${yyjson_SOURCE_DIR}/src/yyjson.c)
target_include_directories(voxmelody-whisper SYSTEM PRIVATE ${yyjson_SOURCE_DIR}/src)
target_link_libraries(voxmelody-whisper PRIVATE whisper)
if(WIN32)
  target_compile_definitions(voxmelody-whisper PRIVATE _CRT_SECURE_NO_WARNINGS NOMINMAX)
  # Backends are plug-ins the engine never links, so they are built on its behalf.
  add_dependencies(voxmelody-whisper ${GGML_AVAILABLE_BACKENDS})
endif()
