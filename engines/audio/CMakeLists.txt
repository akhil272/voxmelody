cmake_minimum_required(VERSION 3.24...3.28)
project(voxmelody-audio LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
# No Visual C++ runtime install is required on the user's computer.
set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded")
# Beside audio.cpp's libraries, which it writes to the same folder.
set(CMAKE_RUNTIME_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/bin)

set(AUDIOCPP_BUILD_C_API ON CACHE BOOL "" FORCE)
# Only the families the catalog offers; add one here when a model joins it.
set(AUDIOCPP_MODEL_SET "custom" CACHE STRING "" FORCE)
set(AUDIOCPP_MODELS "magenta_realtime_2;heartmula;zonos3;qwen3_tts;index_tts2;gradium_phonon;ming3_tts;qwen3_asr;qwen3_forced_aligner;voice_isolator" CACHE STRING "" FORCE)
# Model specs are compiled in, so the engine needs no data folder.
set(AUDIOCPP_DEPLOYMENT_BUILD ON CACHE BOOL "" FORCE)
# Only backends that need no extra install; the CUDA build alone is hundreds of megabytes.
set(ENGINE_ENABLE_CUDA OFF CACHE BOOL "" FORCE)
set(ENGINE_ENABLE_HIP OFF CACHE BOOL "" FORCE)
set(ENGINE_ENABLE_WEBGPU OFF CACHE BOOL "" FORCE)
set(ENGINE_ENABLE_SYCL OFF CACHE BOOL "" FORCE)
set(ENGINE_ENABLE_NATIVE_CPU OFF CACHE BOOL "" FORCE)
if(WIN32)
  # Backends load at runtime, so a PC without Vulkan still starts and each CPU gets its best variant.
  set(ENGINE_ENABLE_VULKAN ON CACHE BOOL "" FORCE)
  set(ENGINE_ENABLE_METAL OFF CACHE BOOL "" FORCE)
  set(ENGINE_ENABLE_CPU_ALL_VARIANTS ON CACHE BOOL "" FORCE)
elseif(APPLE)
  set(ENGINE_ENABLE_VULKAN OFF CACHE BOOL "" FORCE)
  set(ENGINE_ENABLE_METAL ON CACHE BOOL "" FORCE)
  # Apple's compiler has no OpenMP; audio.cpp's own macOS builds turn it off too.
  set(ENGINE_ENABLE_OPENMP OFF CACHE BOOL "" FORCE)
  set(GGML_OPENMP OFF CACHE BOOL "" FORCE)
  set(AUDIOCPP_BUILD_C_API_STATIC ON CACHE BOOL "" FORCE)
  set(GGML_METAL_EMBED_LIBRARY ON CACHE BOOL "" FORCE)
endif()

include(FetchContent)
# Only the engine and what it links are built; the upstream tools are skipped.
FetchContent_Declare(
  audiocpp
  GIT_REPOSITORY https://github.com/0xShug0/audio.cpp.git
  GIT_TAG 04a37f2e80ff2dbcdd84cc67848a970bd02a73e0
  GIT_SUBMODULES ""
  SOURCE_SUBDIR none
)
FetchContent_Declare(
  yyjson
  GIT_REPOSITORY https://github.com/ibireme/yyjson.git
  GIT_TAG 8b4a38dc994a110abaec8a400615567bd996105f
  SOURCE_SUBDIR none
)
FetchContent_MakeAvailable(audiocpp yyjson)
add_subdirectory(${audiocpp_SOURCE_DIR} audiocpp EXCLUDE_FROM_ALL)

add_executable(voxmelody-audio src/main.cpp ${yyjson_SOURCE_DIR}/src/yyjson.c)
target_include_directories(voxmelody-audio SYSTEM PRIVATE ${yyjson_SOURCE_DIR}/src ${audiocpp_SOURCE_DIR}/external/ggml/include)
if(WIN32)
  target_link_libraries(voxmelody-audio PRIVATE audiocpp ggml ggml-base)
  target_compile_definitions(voxmelody-audio PRIVATE _CRT_SECURE_NO_WARNINGS NOMINMAX)
  # Backends are plug-ins the engine never links, so they are built on its behalf.
  add_dependencies(voxmelody-audio ${GGML_AVAILABLE_BACKENDS})
else()
  target_link_libraries(voxmelody-audio PRIVATE audiocpp_static ggml ggml-base)
endif()
