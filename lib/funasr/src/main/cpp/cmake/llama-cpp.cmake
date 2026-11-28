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
