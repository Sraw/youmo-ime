include_directories(${PROJECT_SOURCE_DIR})
# youmo: static, for HarmonyOS's libyoumo_voice.so (which exports none of it) and the host's check against the JNI;
# no C++ API, no install
add_library(sherpa-onnx-c-api STATIC c-api.cc youmo-c-api.cc)
target_link_libraries(sherpa-onnx-c-api sherpa-onnx-core)
target_include_directories(sherpa-onnx-c-api PUBLIC ${PROJECT_SOURCE_DIR})
