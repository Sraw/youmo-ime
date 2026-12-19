// sherpa-onnx/jni/online-recognizer.cc
//
// Copyright (c)  2024  Xiaomi Corporation

#include "sherpa-onnx/csrc/online-recognizer.h"

#include <memory>

#include "sherpa-onnx/csrc/macros.h"
#include "sherpa-onnx/csrc/text-utils.h"
#include "sherpa-onnx/jni/common.h"

namespace sherpa_onnx {

static OnlineModelConfig GetOnlineModelConfig(JNIEnv *env, jclass model_config_cls,
                                       jobject model_config, bool *ok) {
  OnlineModelConfig ans;

  auto fid =
      env->GetFieldID(model_config_cls, "transducer",
                      "Lcom/k2fsa/sherpa/onnx/OnlineTransducerModelConfig;");
  jobject transducer_config = env->GetObjectField(model_config, fid);
  jclass transducer_config_cls = env->GetObjectClass(transducer_config);

  SHERPA_ONNX_JNI_READ_STRING(ans.transducer.encoder, encoder,
                              transducer_config_cls, transducer_config);

  SHERPA_ONNX_JNI_READ_STRING(ans.transducer.decoder, decoder,
                              transducer_config_cls, transducer_config);

  SHERPA_ONNX_JNI_READ_STRING(ans.transducer.joiner, joiner,
                              transducer_config_cls, transducer_config);

  fid = env->GetFieldID(transducer_config_cls, "qnnConfig",
                        "Lcom/k2fsa/sherpa/onnx/QnnConfig;");
  jobject qnn_config = env->GetObjectField(transducer_config, fid);
  jclass qnn_config_cls = env->GetObjectClass(qnn_config);

  SHERPA_ONNX_JNI_READ_STRING(ans.transducer.qnn_config.backend_lib, backendLib,
                              qnn_config_cls, qnn_config);

  SHERPA_ONNX_JNI_READ_STRING(ans.transducer.qnn_config.context_binary,
                              contextBinary, qnn_config_cls, qnn_config);

  SHERPA_ONNX_JNI_READ_STRING(ans.transducer.qnn_config.system_lib, systemLib,
                              qnn_config_cls, qnn_config);

  SHERPA_ONNX_JNI_READ_STRING(ans.tokens, tokens, model_config_cls,
                              model_config);

  SHERPA_ONNX_JNI_READ_INT(ans.num_threads, numThreads, model_config_cls,
                           model_config);

  SHERPA_ONNX_JNI_READ_BOOL(ans.debug, debug, model_config_cls, model_config);

  SHERPA_ONNX_JNI_READ_STRING(ans.provider_config.provider, provider,
                              model_config_cls, model_config);

  SHERPA_ONNX_JNI_READ_STRING(ans.model_type, modelType, model_config_cls,
                              model_config);

  SHERPA_ONNX_JNI_READ_STRING(ans.modeling_unit, modelingUnit, model_config_cls,
                              model_config);

  SHERPA_ONNX_JNI_READ_STRING(ans.bpe_vocab, bpeVocab, model_config_cls,
                              model_config);

  *ok = true;
  return ans;
}

static OnlineRecognizerConfig GetConfig(JNIEnv *env, jobject config, bool *ok) {
  OnlineRecognizerConfig ans;

  jclass cls = env->GetObjectClass(config);
  jfieldID fid;

  // https://docs.oracle.com/javase/7/docs/technotes/guides/jni/spec/types.html
  // https://courses.cs.washington.edu/courses/cse341/99wi/java/tutorial/native1.1/implementing/field.html

  SHERPA_ONNX_JNI_READ_STRING(ans.decoding_method, decodingMethod, cls, config);

  SHERPA_ONNX_JNI_READ_INT(ans.max_active_paths, maxActivePaths, cls, config);

  SHERPA_ONNX_JNI_READ_STRING(ans.hotwords_file, hotwordsFile, cls, config);

  SHERPA_ONNX_JNI_READ_FLOAT(ans.hotwords_score, hotwordsScore, cls, config);

  SHERPA_ONNX_JNI_READ_STRING(ans.rule_fsts, ruleFsts, cls, config);

  SHERPA_ONNX_JNI_READ_STRING(ans.rule_fars, ruleFars, cls, config);

  SHERPA_ONNX_JNI_READ_FLOAT(ans.blank_penalty, blankPenalty, cls, config);

  fid = env->GetFieldID(cls, "featConfig",
                        "Lcom/k2fsa/sherpa/onnx/FeatureConfig;");
  jobject feat_config = env->GetObjectField(config, fid);
  jclass feat_config_cls = env->GetObjectClass(feat_config);

  SHERPA_ONNX_JNI_READ_INT(ans.feat_config.sampling_rate, sampleRate,
                           feat_config_cls, feat_config);

  SHERPA_ONNX_JNI_READ_INT(ans.feat_config.feature_dim, featureDim,
                           feat_config_cls, feat_config);

  SHERPA_ONNX_JNI_READ_FLOAT(ans.feat_config.dither, dither, feat_config_cls,
                             feat_config);

  SHERPA_ONNX_JNI_READ_BOOL(ans.enable_endpoint, enableEndpoint, cls, config);

  fid = env->GetFieldID(cls, "endpointConfig",
                        "Lcom/k2fsa/sherpa/onnx/EndpointConfig;");
  jobject endpoint_config = env->GetObjectField(config, fid);
  jclass endpoint_config_cls = env->GetObjectClass(endpoint_config);

  fid = env->GetFieldID(endpoint_config_cls, "rule1",
                        "Lcom/k2fsa/sherpa/onnx/EndpointRule;");
  jobject rule1 = env->GetObjectField(endpoint_config, fid);
  jclass rule_class = env->GetObjectClass(rule1);

  fid = env->GetFieldID(endpoint_config_cls, "rule2",
                        "Lcom/k2fsa/sherpa/onnx/EndpointRule;");
  jobject rule2 = env->GetObjectField(endpoint_config, fid);

  fid = env->GetFieldID(endpoint_config_cls, "rule3",
                        "Lcom/k2fsa/sherpa/onnx/EndpointRule;");
  jobject rule3 = env->GetObjectField(endpoint_config, fid);

  fid = env->GetFieldID(rule_class, "mustContainNonSilence", "Z");
  ans.endpoint_config.rule1.must_contain_nonsilence =
      env->GetBooleanField(rule1, fid);
  ans.endpoint_config.rule2.must_contain_nonsilence =
      env->GetBooleanField(rule2, fid);
  ans.endpoint_config.rule3.must_contain_nonsilence =
      env->GetBooleanField(rule3, fid);

  fid = env->GetFieldID(rule_class, "minTrailingSilence", "F");
  ans.endpoint_config.rule1.min_trailing_silence =
      env->GetFloatField(rule1, fid);
  ans.endpoint_config.rule2.min_trailing_silence =
      env->GetFloatField(rule2, fid);
  ans.endpoint_config.rule3.min_trailing_silence =
      env->GetFloatField(rule3, fid);

  fid = env->GetFieldID(rule_class, "minUtteranceLength", "F");
  ans.endpoint_config.rule1.min_utterance_length =
      env->GetFloatField(rule1, fid);
  ans.endpoint_config.rule2.min_utterance_length =
      env->GetFloatField(rule2, fid);
  ans.endpoint_config.rule3.min_utterance_length =
      env->GetFloatField(rule3, fid);

  //---------- model config ----------
  fid = env->GetFieldID(cls, "modelConfig",
                        "Lcom/k2fsa/sherpa/onnx/OnlineModelConfig;");
  jobject model_config = env->GetObjectField(config, fid);
  jclass model_config_cls = env->GetObjectClass(model_config);

  ans.model_config =
      GetOnlineModelConfig(env, model_config_cls, model_config, ok);

  if (!*ok) {
    return ans;
  }

  *ok = false;

  // youmo: no LM or CTC FST decoder here (lib/sherpa-onnx/README.md); the
  // Kotlin config has neither

  // youmo: nor the homophone replacer (upstream's `hr`): the app puts in the
  // user's words itself (VoiceHomophones); the Kotlin config has no `hr`

  *ok = true;
  return ans;
}

}  // namespace sherpa_onnx

SHERPA_ONNX_EXTERN_C
JNIEXPORT jlong JNICALL
Java_com_k2fsa_sherpa_onnx_OnlineRecognizer_newFromAsset(JNIEnv *env,
                                                         jobject /*obj*/,
                                                         jobject asset_manager,
                                                         jobject _config) {
#if __ANDROID_API__ >= 9
  AAssetManager *mgr = AAssetManager_fromJava(env, asset_manager);
  if (!mgr) {
    SHERPA_ONNX_LOGE("Failed to get asset manager: %p", mgr);
    return 0;
  }
#endif
  bool ok = false;
  auto config = sherpa_onnx::GetConfig(env, _config, &ok);

  if (!ok) {
    SHERPA_ONNX_LOGE("Please read the error message carefully");
    return 0;
  }

  if (config.model_config.debug) {
#if __ANDROID_API__
    auto str_vec = sherpa_onnx::SplitString(config.ToString(), 128);
    for (const auto &s : str_vec) {
      SHERPA_ONNX_LOGE("%s", s.c_str());
    }
#else
    SHERPA_ONNX_LOGE("%s", config.ToString().c_str());
#endif
  }

#if __ANDROID_API__ >= 9
  if (!config.Validate(mgr)) {
    SHERPA_ONNX_LOGE("Errors found in config!");
    return 0;
  }
#else
  if (!config.Validate()) {
    SHERPA_ONNX_LOGE("Errors found in config!");
    return 0;
  }
#endif

  sherpa_onnx::OnlineRecognizer *recognizer = nullptr;
  try {
    recognizer = new sherpa_onnx::OnlineRecognizer(
#if __ANDROID_API__ >= 9
        mgr,
#endif
        config);
  } catch (const std::exception &e) {
    RethrowCxxExceptionAsJava(env, e, "Failed to create OnlineRecognizer");
    return 0;
  }

  return (jlong)recognizer;
}

SHERPA_ONNX_EXTERN_C
JNIEXPORT jlong JNICALL Java_com_k2fsa_sherpa_onnx_OnlineRecognizer_newFromFile(
    JNIEnv *env, jobject /*obj*/, jobject _config) {
  bool ok = false;
  auto config = sherpa_onnx::GetConfig(env, _config, &ok);

  if (!ok) {
    SHERPA_ONNX_LOGE("Please read the error message carefully");
    return 0;
  }

  if (config.model_config.debug) {
#if __ANDROID_API__
    auto str_vec = sherpa_onnx::SplitString(config.ToString(), 128);
    for (const auto &s : str_vec) {
      SHERPA_ONNX_LOGE("%s", s.c_str());
    }
#else
    SHERPA_ONNX_LOGE("%s", config.ToString().c_str());
#endif
  }

  if (!config.Validate()) {
    SHERPA_ONNX_LOGE("Errors found in config!");
    return 0;
  }

  // youmo: what the model's making throws (a resource pack's model that cannot
  // be mapped, MapFile) is a Java RuntimeException, caught by voice input; out
  // of here uncaught it ended the process
  return SafeJNI(
      env, "OnlineRecognizer_newFromFile",
      [&]() -> jlong { return (jlong) new sherpa_onnx::OnlineRecognizer(config); },
      (jlong)0);
}

SHERPA_ONNX_EXTERN_C
JNIEXPORT void JNICALL
Java_com_k2fsa_sherpa_onnx_OnlineRecognizer_prependAdspLibraryPath(
    JNIEnv *env, jclass /*cls*/, jstring new_path) {
  const char *p = env->GetStringUTFChars(new_path, nullptr);
  sherpa_onnx::PrependAdspLibraryPath(p);

  env->ReleaseStringUTFChars(new_path, p);
}

SHERPA_ONNX_EXTERN_C
JNIEXPORT void JNICALL Java_com_k2fsa_sherpa_onnx_OnlineRecognizer_delete(
    JNIEnv * /*env*/, jobject /*obj*/, jlong ptr) {
  delete reinterpret_cast<sherpa_onnx::OnlineRecognizer *>(ptr);
}

SHERPA_ONNX_EXTERN_C
JNIEXPORT void JNICALL Java_com_k2fsa_sherpa_onnx_OnlineRecognizer_reset(
    JNIEnv *env, jobject /*obj*/, jlong ptr, jlong stream_ptr) {
  auto recognizer = reinterpret_cast<sherpa_onnx::OnlineRecognizer *>(ptr);
  auto stream = reinterpret_cast<sherpa_onnx::OnlineStream *>(stream_ptr);
  // youmo: what decoding throws (Ort::Exception, bad_alloc) is a Java
  // RuntimeException here and below, caught by voice input; out of a JNI frame
  // uncaught it ended the process
  SafeJNI(env, "OnlineRecognizer_reset", [&]() { recognizer->Reset(stream); });
}

SHERPA_ONNX_EXTERN_C
JNIEXPORT jboolean JNICALL Java_com_k2fsa_sherpa_onnx_OnlineRecognizer_isReady(
    JNIEnv *env, jobject /*obj*/, jlong ptr, jlong stream_ptr) {
  auto recognizer = reinterpret_cast<sherpa_onnx::OnlineRecognizer *>(ptr);
  auto stream = reinterpret_cast<sherpa_onnx::OnlineStream *>(stream_ptr);

  return SafeJNI(
      env, "OnlineRecognizer_isReady",
      [&]() -> jboolean { return recognizer->IsReady(stream); },
      (jboolean)JNI_FALSE);
}

SHERPA_ONNX_EXTERN_C
JNIEXPORT jboolean JNICALL
Java_com_k2fsa_sherpa_onnx_OnlineRecognizer_isEndpoint(JNIEnv *env,
                                                       jobject /*obj*/,
                                                       jlong ptr,
                                                       jlong stream_ptr) {
  auto recognizer = reinterpret_cast<sherpa_onnx::OnlineRecognizer *>(ptr);
  auto stream = reinterpret_cast<sherpa_onnx::OnlineStream *>(stream_ptr);

  return SafeJNI(
      env, "OnlineRecognizer_isEndpoint",
      [&]() -> jboolean { return recognizer->IsEndpoint(stream); },
      (jboolean)JNI_FALSE);
}

SHERPA_ONNX_EXTERN_C
JNIEXPORT void JNICALL Java_com_k2fsa_sherpa_onnx_OnlineRecognizer_decode(
    JNIEnv *env, jobject /*obj*/, jlong ptr, jlong stream_ptr) {
  auto recognizer = reinterpret_cast<sherpa_onnx::OnlineRecognizer *>(ptr);
  auto stream = reinterpret_cast<sherpa_onnx::OnlineStream *>(stream_ptr);

  SafeJNI(env, "OnlineRecognizer_decode",
          [&]() { recognizer->DecodeStream(stream); });
}

SHERPA_ONNX_EXTERN_C
JNIEXPORT jlong JNICALL
Java_com_k2fsa_sherpa_onnx_OnlineRecognizer_createStream(JNIEnv *env,
                                                         jobject /*obj*/,
                                                         jlong ptr,
                                                         jstring hotwords) {
  auto recognizer = reinterpret_cast<sherpa_onnx::OnlineRecognizer *>(ptr);

  const char *p = env->GetStringUTFChars(hotwords, nullptr);
  if (!p) return 0;  // OutOfMemoryError pending
  std::string hws = p;
  env->ReleaseStringUTFChars(hotwords, p);

  // youmo: building the hotwords' graph (~78k words) can throw (bad_alloc): a
  // Java RuntimeException, as createStreamWithBlocked's
  // The user is responsible to free the returned pointer.
  return SafeJNI(
      env, "OnlineRecognizer_createStream",
      [&]() -> jlong {
        std::unique_ptr<sherpa_onnx::OnlineStream> stream =
            hws.empty() ? recognizer->CreateStream()
                        : recognizer->CreateStream(hws);
        return (jlong)stream.release();
      },
      (jlong)0);
}

// youmo: hotwords and phrases never to recognize, each "/"-separated
SHERPA_ONNX_EXTERN_C
JNIEXPORT jlong JNICALL
Java_com_k2fsa_sherpa_onnx_OnlineRecognizer_createStreamWithBlocked(
    JNIEnv *env, jobject /*obj*/, jlong ptr, jstring j_hotwords,
    jstring j_blocked) {
  return SafeJNI(
      env, "OnlineRecognizer_createStreamWithBlocked",
      [&]() -> jlong {
        auto recognizer =
            reinterpret_cast<sherpa_onnx::OnlineRecognizer *>(ptr);
        auto str = [env](jstring j) {
          std::string s;
          if (!j) return s;
          const char *utf = env->GetStringUTFChars(j, nullptr);
          if (utf) {
            s = utf;
            env->ReleaseStringUTFChars(j, utf);
          }
          return s;
        };
        std::unique_ptr<sherpa_onnx::OnlineStream> s =
            recognizer->CreateStream(str(j_hotwords), str(j_blocked));
        return (jlong)s.release();
      },
      (jlong)0);
}

SHERPA_ONNX_EXTERN_C
JNIEXPORT jobject JNICALL Java_com_k2fsa_sherpa_onnx_OnlineRecognizer_getResult(
    JNIEnv *env, jobject /*obj*/, jlong ptr, jlong stream_ptr) {
  auto recognizer = reinterpret_cast<sherpa_onnx::OnlineRecognizer *>(ptr);
  auto stream = reinterpret_cast<sherpa_onnx::OnlineStream *>(stream_ptr);

  sherpa_onnx::OnlineRecognizerResult result;
  if (!SafeJNI(
          env, "OnlineRecognizer_getResult",
          [&]() -> bool {
            result = recognizer->GetResult(stream);
            return true;
          },
          false)) {
    return nullptr;
  }

  // Find the OnlineRecognizerResult class
  jclass cls = env->FindClass("com/k2fsa/sherpa/onnx/OnlineRecognizerResult");
  if (cls == nullptr) {
    SHERPA_ONNX_LOGE("Failed to find class OnlineRecognizerResult");
    return nullptr;
  }

  // (String, String[], float[], float[], String[] nbest, float[])V
  jmethodID ctor = env->GetMethodID(cls, "<init>",
                                    "(Ljava/lang/String;[Ljava/lang/String;[F[F"
                                    "[Ljava/lang/String;[F)V");

  // text
  jstring text = SafeNewStringUTF(env, result.text);

  // tokens
  jclass string_cls = env->FindClass("java/lang/String");
  jobjectArray tokens =
      env->NewObjectArray(result.tokens.size(), string_cls, nullptr);
  for (size_t i = 0; i < result.tokens.size(); ++i) {
    jstring token_str = SafeNewStringUTF(env, result.tokens[i]);
    env->SetObjectArrayElement(tokens, i, token_str);
    env->DeleteLocalRef(token_str);
  }

  // timestamps
  jfloatArray timestamps = env->NewFloatArray(result.timestamps.size());
  env->SetFloatArrayRegion(timestamps, 0, result.timestamps.size(),
                           result.timestamps.data());

  // ys_probs
  jfloatArray ys_probs = env->NewFloatArray(result.ys_probs.size());
  env->SetFloatArrayRegion(ys_probs, 0, result.ys_probs.size(),
                           result.ys_probs.data());

  // youmo: the beam's hypotheses, best first, and their scores
  jobjectArray nbest =
      env->NewObjectArray(result.nbest.size(), string_cls, nullptr);
  for (size_t i = 0; i < result.nbest.size(); ++i) {
    jstring s = SafeNewStringUTF(env, result.nbest[i]);
    env->SetObjectArrayElement(nbest, i, s);
    env->DeleteLocalRef(s);
  }
  jfloatArray nbest_scores = env->NewFloatArray(result.nbest_scores.size());
  env->SetFloatArrayRegion(nbest_scores, 0, result.nbest_scores.size(),
                           result.nbest_scores.data());

  // Construct and return OnlineRecognizerResult
  jobject obj = env->NewObject(cls, ctor, text, tokens, timestamps, ys_probs,
                               nbest, nbest_scores);

  // Delete local references
  env->DeleteLocalRef(string_cls);
  env->DeleteLocalRef(nbest);
  env->DeleteLocalRef(nbest_scores);
  env->DeleteLocalRef(text);
  env->DeleteLocalRef(tokens);
  env->DeleteLocalRef(timestamps);
  env->DeleteLocalRef(ys_probs);
  env->DeleteLocalRef(cls);

  return obj;
}
