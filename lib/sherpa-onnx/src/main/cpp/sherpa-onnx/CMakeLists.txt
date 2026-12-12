add_subdirectory(csrc)
if(SHERPA_ONNX_ENABLE_JNI)
  add_subdirectory(jni)
endif()

# youmo: HarmonyOS's voice (lib/sherpa-onnx/README.md, "The C door")
if(SHERPA_ONNX_ENABLE_C_API)
  add_subdirectory(c-api)
endif()

