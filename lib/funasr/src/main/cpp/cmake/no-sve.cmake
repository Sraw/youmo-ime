# cmake -DOBJDUMP=<llvm-objdump> -DLIB=<.so> -DSTAMP=<file> -P no-sve.cmake: fails if LIB has an SVE or SME
# instruction (one naming a z, p or za register, or one of their own without such operands) or one objdump cannot
# decode, else touches STAMP. A variant for phones without SVE that has one dies of SIGILL there.
execute_process(COMMAND "${OBJDUMP}" -d --no-show-raw-insn "${LIB}" OUTPUT_FILE "${STAMP}.s" RESULT_VARIABLE rc)
if(rc)
  file(REMOVE "${STAMP}.s")
  message(FATAL_ERROR "no-sve.cmake: ${OBJDUMP} failed on ${LIB}")
endif()
file(STRINGS "${STAMP}.s" hits REGEX
  "^ *[0-9a-f]+: *\t(.*[\t ,{](z[0-9]+|p[0-9]+[./]|za|zt0)|(smstart|smstop|rdsvl|addsvl|addspl|rdvl|addvl|addpl|cnt[bhwd]|(sq|uq)?(inc|dec)[bhwd]|prf[bhwd]|ptrue|pfalse|whilel|whileg)|.*<unknown>)")
file(REMOVE "${STAMP}.s")
list(LENGTH hits n)
if(n GREATER 0)
  list(GET hits 0 first)
  message(FATAL_ERROR "no-sve.cmake: ${LIB} has ${n} SVE/SME or undecodable instructions, the first:\n${first}")
endif()
file(TOUCH "${STAMP}")
