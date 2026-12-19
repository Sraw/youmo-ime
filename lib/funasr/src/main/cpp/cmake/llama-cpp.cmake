# llama.cpp and ggml (MIT) at 8086439a, the commit Fun-ASR's runtime was measured on, SHA-256 checked.
# GitHub's archive of a commit: should its bytes ever change, the same archive goes to this fork's release
# llama-cpp-8086439a and the URL here points there. Another commit: recheck fa-encoder.cpp's weights set on several
# threads at once (each set must convert its own tensor alone) and the patch below.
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

# Ours too: of ggml's CPU variants for Android only the two that ship (../CMakeLists.txt). NDK r30's clang crashes on the
# SVE2 code of the armv9 ones.
set(_variants "${llama_cpp_SOURCE_DIR}/ggml/src/CMakeLists.txt")
file(READ "${_variants}" _src)
string(REGEX REPLACE "ggml_add_cpu_backend_variant\\(android_armv(8\\.0|8\\.2_1|9)[^)]*\\)" "" _src_ours "${_src}")
if(NOT _src_ours STREQUAL _src)
  file(WRITE "${_variants}" "${_src_ours}")
endif()
if(_src_ours MATCHES "ggml_add_cpu_backend_variant\\(android_armv9")
  message(FATAL_ERROR "llama-cpp.cmake: ggml/src/CMakeLists.txt still has armv9 variants, is not as the patch expects")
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
# Arm's KleidiAI kernels for Q8_0 and Q4_0 matmuls (Apache-2.0), at the version this ggml asks for, SHA-256 checked:
# declared first, so ggml's own declaration (MD5 only) is not the one used. Off: ggml's repack alone (host-golden.sh).
option(FA_KLEIDIAI "Arm KleidiAI kernels in the CPU backends" ON)
set(GGML_CPU_KLEIDIAI ${FA_KLEIDIAI} CACHE BOOL "" FORCE)
if(FA_KLEIDIAI)
  FetchContent_Declare(KleidiAI_Download
    URL "https://github.com/ARM-software/kleidiai/releases/download/v1.24.0/kleidiai-v1.24.0-src.tar.gz"
    URL_HASH "SHA256=9348b969e042d8890a54b01a463dbe71f5a4c074b5329e9c26a85ef3b68aa19b"
    DOWNLOAD_EXTRACT_TIMESTAMP NEW
    EXCLUDE_FROM_ALL)
  # Ours, on the extracted sources (once: the marker says so): every CPU variant compiles the same KleidiAI files, and
  # a source's options are its directory's, so the last variant's (armv9.2: SVE, SME) were every variant's.
  set(_cpu_cmake "${llama_cpp_SOURCE_DIR}/ggml/src/ggml-cpu/CMakeLists.txt")
  file(READ "${_cpu_cmake}" _src)
  if(NOT _src MATCHES "youmo: per variant")
    set(_kai [=[        set_source_files_properties(${GGML_KLEIDIAI_SOURCES} PROPERTIES COMPILE_OPTIONS "${PRIVATE_ARCH_FLAGS}")
]=])
    set(_kai_ours [=[        # youmo: per variant, the variant compiling them its own options
        foreach(_kai_flag IN LISTS PRIVATE_ARCH_FLAGS)
            set_property(SOURCE ${GGML_KLEIDIAI_SOURCES} APPEND PROPERTY COMPILE_OPTIONS
                "$<$<STREQUAL:$<TARGET_PROPERTY:NAME>,${GGML_CPU_NAME}>:${_kai_flag}>")
        endforeach()
]=])
    string(FIND "${_src}" "${_kai}" _at)
    if(_at EQUAL -1)
      message(FATAL_ERROR "llama-cpp.cmake: ggml-cpu/CMakeLists.txt is not as the patch expects")
    endif()
    string(REPLACE "${_kai}" "${_kai_ours}" _src "${_src}")
    file(WRITE "${_cpu_cmake}" "${_src}")
  endif()
endif()

add_subdirectory(${llama_cpp_SOURCE_DIR} ${llama_cpp_BINARY_DIR} EXCLUDE_FROM_ALL)
