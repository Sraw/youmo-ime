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

# Ours, on the extracted sources (once: the marker says so): a tensor copied out of the mapping, as the CPU's repack
# copies the LLM's matrices, gives its pages of it back, ~250 MB of RSS on a phone that repacks.
# MADV_DONTNEED, not munmap: a tensor that reads the same bytes from the mapping (a tied one) faults them back in.
set(_loader "${llama_cpp_SOURCE_DIR}/src/llama-model-loader.cpp")
file(READ "${_loader}" _src)
if(NOT _src MATCHES "youmo: pages back")
  set(_include [=[#include "llama-model-loader.h"
]=])
  set(_set [=[            } else {
                ggml_backend_tensor_set(cur, data, 0, n_size);
            }
        } else {
            const auto & file = files.at(weight->idx);
]=])
  set(_set_ours [=[            } else {
                ggml_backend_tensor_set(cur, data, 0, n_size);
#if defined(__linux__)
                // youmo: pages back. Copied out, never read from the mapping again (a tied tensor faults them in)
                if (!check_tensors) {
                    const uintptr_t page = (uintptr_t) sysconf(_SC_PAGESIZE);
                    const uintptr_t first = ((uintptr_t) data + page - 1) & ~(page - 1);
                    const uintptr_t last = ((uintptr_t) data + n_size) & ~(page - 1);
                    if (last > first) {
                        madvise((void *) first, last - first, MADV_DONTNEED);
                    }
                }
#endif
            }
        } else {
            const auto & file = files.at(weight->idx);
]=])
  string(FIND "${_src}" "${_set}" _at)
  string(FIND "${_src}" "${_include}" _at_include)
  if(_at EQUAL -1 OR _at_include EQUAL -1)
    message(FATAL_ERROR "llama-cpp.cmake: llama-model-loader.cpp is not as the patch expects")
  endif()
  string(REPLACE "${_set}" "${_set_ours}" _src "${_src}")
  string(REPLACE "${_include}" "${_include}#if defined(__linux__)\n#include <sys/mman.h>\n#include <unistd.h>\n#endif\n" _src "${_src}")
  file(WRITE "${_loader}" "${_src}")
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

add_subdirectory(${llama_cpp_SOURCE_DIR} ${llama_cpp_BINARY_DIR} EXCLUDE_FROM_ALL)
