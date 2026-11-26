# llama.cpp and ggml (MIT) at 8086439a, the commit Fun-ASR's runtime was measured on, SHA-256 checked.
# GitHub's archive of a commit: should its bytes ever change, the same archive goes to this fork's release
# llama-cpp-8086439a and the URL here points there.
include(FetchContent)

set(llama_cpp_URL "https://github.com/ggml-org/llama.cpp/archive/8086439a4cea94c71a5dfb8fe4ad1546aebd640f.tar.gz")
set(llama_cpp_HASH "SHA256=1984103666eb25bd45110a40cba22b9d4286116f26e51bbc76f6f41dc86bc7b5")

FetchContent_Declare(llama_cpp URL ${llama_cpp_URL} URL_HASH ${llama_cpp_HASH})
FetchContent_GetProperties(llama_cpp)
if(NOT llama_cpp_POPULATED)
  message(STATUS "Downloading llama.cpp from ${llama_cpp_URL}")
  FetchContent_Populate(llama_cpp)
endif()

set(LLAMA_BUILD_COMMON OFF CACHE BOOL "" FORCE)
set(LLAMA_BUILD_TESTS OFF CACHE BOOL "" FORCE)
set(LLAMA_BUILD_TOOLS OFF CACHE BOOL "" FORCE)
set(LLAMA_BUILD_EXAMPLES OFF CACHE BOOL "" FORCE)
set(LLAMA_BUILD_SERVER OFF CACHE BOOL "" FORCE)
set(LLAMA_BUILD_APP OFF CACHE BOOL "" FORCE)
set(LLAMA_BUILD_UI OFF CACHE BOOL "" FORCE)
set(LLAMA_OPENSSL OFF CACHE BOOL "" FORCE)
set(LLAMA_ALL_WARNINGS OFF CACHE BOOL "" FORCE)
# CPU only: ggml's thread pool (our cores and short spins) rather than OpenMP's
set(GGML_OPENMP OFF CACHE BOOL "" FORCE)
set(GGML_METAL OFF CACHE BOOL "" FORCE)
set(GGML_BLAS OFF CACHE BOOL "" FORCE)
set(GGML_VULKAN OFF CACHE BOOL "" FORCE)
set(GGML_CPU_KLEIDIAI OFF CACHE BOOL "" FORCE)

# llama.cpp's top level points the output directories at its own bin/; the libraries belong where the caller's go
set(_fa_lib_dir "${CMAKE_LIBRARY_OUTPUT_DIRECTORY}")
set(_fa_run_dir "${CMAKE_RUNTIME_OUTPUT_DIRECTORY}")
add_subdirectory(${llama_cpp_SOURCE_DIR} ${llama_cpp_BINARY_DIR} EXCLUDE_FROM_ALL)
set(CMAKE_LIBRARY_OUTPUT_DIRECTORY "${_fa_lib_dir}")
set(CMAKE_RUNTIME_OUTPUT_DIRECTORY "${_fa_run_dir}")
