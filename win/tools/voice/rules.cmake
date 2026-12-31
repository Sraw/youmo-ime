# clang-cl takes a path in /Users for the switch /U, but not after --
foreach(name C CXX)
  string(REPLACE "-c <SOURCE>" "-c -- <SOURCE>" CMAKE_${name}_COMPILE_OBJECT "${CMAKE_${name}_COMPILE_OBJECT}")
endforeach()
set(CMAKE_NINJA_CMCLDEPS_RC 0)
