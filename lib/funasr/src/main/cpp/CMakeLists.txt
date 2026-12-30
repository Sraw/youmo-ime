# Fun-ASR-Nano's runtime on llama.cpp/ggml: on Android the JNI library and the CPU backend variants the module's
# Gradle build names; on HarmonyOS static libraries for libyoumo_voice.so (harmony/tools/build-voice.sh); on a host
# the runtime alone, for fa-replay and the golden comparison (host-golden.sh).
cmake_minimum_required(VERSION 3.22)
project(funasr C CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

if(ANDROID)
  # a backend per CPU feature set, ggml picking the best this phone has at fa_open; the rest built for plain armv8-a
  set(BUILD_SHARED_LIBS ON CACHE BOOL "" FORCE)
  set(GGML_BACKEND_DL ON CACHE BOOL "" FORCE)
  set(GGML_CPU_ALL_VARIANTS ON CACHE BOOL "" FORCE)
  set(GGML_NATIVE OFF CACHE BOOL "" FORCE)
elseif(OHOS)
  # one CPU backend linked in: ggml's variants are for Linux and Android alone (any other ARM system is a fatal
  # error), and a backend loaded at run time needs shared libraries. FA_OHOS_ARCH: what it is compiled for, Android's
  # lower variant until a phone shows i8mm is there to count on
  set(FA_OHOS_ARCH "armv8.2-a+dotprod+fp16" CACHE STRING "-march of HarmonyOS's CPU backend")
  set(BUILD_SHARED_LIBS OFF CACHE BOOL "" FORCE)
  set(GGML_BACKEND_DL OFF CACHE BOOL "" FORCE)
  set(GGML_CPU_ALL_VARIANTS OFF CACHE BOOL "" FORCE)
  set(GGML_NATIVE OFF CACHE BOOL "" FORCE)
  set(GGML_CPU_ARM_ARCH ${FA_OHOS_ARCH} CACHE STRING "" FORCE)
else()
  set(BUILD_SHARED_LIBS OFF CACHE BOOL "" FORCE)
  # the instructions fa_cpu_missing asks a CPU for and no others, not those of the computer that builds
  set(GGML_NATIVE OFF CACHE BOOL "" FORCE)
  if(CMAKE_SYSTEM_PROCESSOR MATCHES "^(x86_64|AMD64|amd64)$")
    foreach(i SSE42 AVX AVX2 BMI2 FMA F16C)
      set(GGML_${i} ON CACHE BOOL "" FORCE)
    endforeach()
    foreach(i AVX_VNNI AVX512 AVX512_VBMI AVX512_VNNI AVX512_BF16 AMX_TILE AMX_INT8 AMX_BF16)
      set(GGML_${i} OFF CACHE BOOL "" FORCE)
    endforeach()
    set(FA_KLEIDIAI OFF CACHE BOOL "" FORCE)
  else()
    set(FA_HOST_ARCH "armv8.2-a+dotprod+fp16" CACHE STRING "-march of a computer's CPU backend; a phone's other in host-golden.sh")
    set(GGML_CPU_ARM_ARCH ${FA_HOST_ARCH} CACHE STRING "" FORCE)
  endif()
endif()

include(cmake/llama-cpp.cmake)

if(ANDROID)
  # Android loads lib<name>.so by that name: no versioned sonames; and llama.cpp points its libraries at its own bin/,
  # where Gradle does not pack from. Of ggml's CPU variants llama-cpp.cmake keeps these two.
  foreach(t llama ggml ggml-base ggml-cpu-android_armv8.2_2 ggml-cpu-android_armv8.6_1)
    if(TARGET ${t})
      set_property(TARGET ${t} PROPERTY VERSION)
      set_property(TARGET ${t} PROPERTY SOVERSION)
      set_property(TARGET ${t} PROPERTY LIBRARY_OUTPUT_DIRECTORY "${CMAKE_LIBRARY_OUTPUT_DIRECTORY}")
    endif()
  endforeach()
endif()

set(FA_DIR ${CMAKE_CURRENT_SOURCE_DIR}/funasr)
add_library(funasr-core STATIC
  ${FA_DIR}/fa.cpp
  ${FA_DIR}/fa-decoder.cpp
  ${FA_DIR}/fa-draft.cpp
  ${FA_DIR}/fa-encoder.cpp
  ${FA_DIR}/fa-fbank.cpp
  ${FA_DIR}/fa-load.cpp
  ${FA_DIR}/fa-loop.cpp
  ${FA_DIR}/fa-part.cpp
  ${FA_DIR}/fa-text.cpp
)
target_include_directories(funasr-core PUBLIC ${FA_DIR})
target_link_libraries(funasr-core PUBLIC llama ggml ${CMAKE_DL_LIBS})

if(ANDROID)
  add_library(funasr-jni SHARED ${FA_DIR}/fa-jni.cpp)
  target_link_libraries(funasr-jni PRIVATE funasr-core log)
  target_link_options(funasr-jni PRIVATE -Wl,--gc-sections -Wl,--exclude-libs,ALL)
  # they run on phones without SVE or SME
  set(stamps)
  foreach(t ggml-cpu-android_armv8.2_2 ggml-cpu-android_armv8.6_1)
    set(stamp ${CMAKE_CURRENT_BINARY_DIR}/${t}.no-sve)
    add_custom_command(OUTPUT ${stamp}
      COMMAND ${CMAKE_COMMAND} -DOBJDUMP=${CMAKE_OBJDUMP} -DLIB=$<TARGET_FILE:${t}> -DSTAMP=${stamp}
        -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/no-sve.cmake
      DEPENDS ${t} ${CMAKE_CURRENT_SOURCE_DIR}/cmake/no-sve.cmake
      VERBATIM)
    list(APPEND stamps ${stamp})
  endforeach()
  add_custom_target(fa-no-sve DEPENDS ${stamps})
  add_dependencies(funasr-jni fa-no-sve)
elseif(NOT OHOS)
  find_package(Threads REQUIRED)
  add_executable(fa-replay tools/fa-replay.cpp)
  target_link_libraries(fa-replay PRIVATE funasr-core Threads::Threads)
  add_executable(fa-parts EXCLUDE_FROM_ALL tools/fa-parts.cpp)
  target_link_libraries(fa-parts PRIVATE funasr-core Threads::Threads)
  # funasr-cli builds as measured (their own sources and headers, not in this repository), each against the same ggml:
  # -DFA_REF_CLIS=a.cpp;b.cpp gives ref-a and ref-b
  foreach(src ${FA_REF_CLIS})
    get_filename_component(stem ${src} NAME_WE)
    add_executable(ref-${stem} ${src})
    target_include_directories(ref-${stem} PRIVATE ${FA_REF_INCLUDE})
    target_link_libraries(ref-${stem} PRIVATE llama ggml Threads::Threads)
  endforeach()
endif()
