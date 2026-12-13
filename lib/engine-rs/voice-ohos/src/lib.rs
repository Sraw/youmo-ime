//! libyoumo_voice.so: voice input's native side on HarmonyOS, loaded when the microphone is first used. sherpa-onnx
//! (X-ASR and silero, through its C door `youmo-c-api.h`), Fun-ASR's runtime (`fa.h`) and onnxruntime (the polish
//! tagger, harmony/voice/door.cpp) are linked in, none of their symbols exported but the door's table, which
//! libyoumo_ohos.so dlopens it for. Built for HarmonyOS alone (harmony/tools/build-voice.sh).

#[cfg(target_env = "ohos")]
mod ohos;
