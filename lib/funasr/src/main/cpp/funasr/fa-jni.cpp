/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
#include <jni.h>

#include <cstdio>
#include <exception>
#include <mutex>
#include <string>
#include <vector>

#include "fa-impl.h"

// FunAsr's natives (lib/funasr's Kotlin): its companion's @JvmStatic externals, static methods of FunAsr itself.
namespace {

constexpr int kOut = 16384;

// GetStringUTFChars is modified UTF-8, which writes a character past U+FFFF as two surrogates
// nothing after an exception: a JNI call with one pending aborts under CheckJNI, so one check after all reads does
std::string to_utf8(JNIEnv *env, jstring s) {
    if (env->ExceptionCheck()) return {};
    const jsize n = env->GetStringLength(s);
    const jchar *c = env->GetStringChars(s, nullptr);
    if (!c) return {};  // OutOfMemoryError pending, thrown on return to Kotlin
    std::string r = fa::utf16_to_8(reinterpret_cast<const char16_t *>(c), (size_t)n);
    env->ReleaseStringChars(s, c);
    return r;
}

// FunAsr.Result's class and constructor, looked up once; a lookup that failed is tried again, its error thrown each time
std::mutex result_mu;
jclass result_cls = nullptr;
jmethodID result_init = nullptr;

bool result_class(JNIEnv *env) {
    std::lock_guard<std::mutex> lock(result_mu);
    if (result_cls) return true;
    jclass cls = env->FindClass("org/fcitx/fcitx5/android/funasr/FunAsr$Result");
    if (!cls) return false;  // NoClassDefFoundError pending: the keep rule for it went
    // NoSuchMethodError pending when the signature drifted from the Kotlin constructor
    jmethodID init = env->GetMethodID(cls, "<init>", "(Ljava/lang/String;IFFFIIIZZ)V");
    if (init) {
        result_cls = (jclass)env->NewGlobalRef(cls);
        result_init = init;
    }
    env->DeleteLocalRef(cls);
    return result_cls != nullptr;
}

jobject result(JNIEnv *env, const char *text, int32_t code, const fa_stats &st) {
    if (!result_class(env)) return nullptr;
    std::u16string u = code > 0 ? fa::utf8_to_16(std::string(text, code)) : std::u16string();
    jstring js = env->NewString(reinterpret_cast<const jchar *>(u.data()), (jsize)u.size());
    if (!js) return nullptr;  // OutOfMemoryError pending
    jobject r = env->NewObject(result_cls, result_init, js, code, st.enc_ms, st.prefill_ms, st.dec_ms, st.n_tokens,
                               st.n_draft, st.n_accepted, (jboolean)(st.hit_cap != 0), (jboolean)(st.loop_cut != 0));
    env->DeleteLocalRef(js);
    return r;
}

std::vector<float> samples(JNIEnv *env, jfloatArray pcm, jint offset, jint n) {
    std::vector<float> v((size_t)n);
    env->GetFloatArrayRegion(pcm, offset, n, v.data());
    return v;
}

// a null array as none, a null element as empty
std::vector<std::string> strings(JNIEnv *env, jobjectArray a) {
    std::vector<std::string> out;
    const jsize n = a ? env->GetArrayLength(a) : 0;
    for (jsize i = 0; i < n && !env->ExceptionCheck(); i++) {
        auto s = (jstring)env->GetObjectArrayElement(a, i);
        out.push_back(s ? to_utf8(env, s) : std::string());
        if (s) env->DeleteLocalRef(s);
    }
    return out;
}

fa_ctx *ctx(jlong p) { return reinterpret_cast<fa_ctx *>(p); }

// fa.cpp lets C++ exceptions out (an allocation for the pack's weights, the tokenizer's): one crossing JNI ends the
// process, so each becomes the call's own failure, FA_ERROR as HarmonyOS's door has it
template<typename F>
int32_t fa_guarded(F f) {
    try {
        return f();
    } catch (...) {
        return FA_ERROR;
    }
}

// the vectors and strings built around a call can throw too (std::bad_alloc): thrown to Kotlin as the call's failure,
// not let out across JNI
template<typename R, typename F>
R jni_guarded(JNIEnv *env, F f) {
    try {
        return f();
    } catch (...) {
        if (!env->ExceptionCheck()) env->ThrowNew(env->FindClass("java/lang/IllegalStateException"), "Fun-ASR: native exception");
        return R{};
    }
}

}  // namespace

extern "C" {

JNIEXPORT jint JNICALL Java_org_fcitx_fcitx5_android_funasr_FunAsr_nativeCpuMissing(JNIEnv *, jclass) {
    return (jint)fa_cpu_missing();
}

JNIEXPORT jstring JNICALL Java_org_fcitx_fcitx5_android_funasr_FunAsr_nativeCpuInfo(JNIEnv *env, jclass) {
    char buf[1024];
    int32_t n = 0;
    try {
        n = fa_cpu_info(buf, (int32_t)sizeof buf - 1);
    } catch (...) {
    }
    buf[n > 0 ? n : 0] = 0;
    return env->NewStringUTF(buf);
}

JNIEXPORT jlong JNICALL Java_org_fcitx_fcitx5_android_funasr_FunAsr_nativeOpen(
    JNIEnv *env, jclass, jstring backend_dir, jstring encoder, jstring llm, jint threads, jlong cpu_mask, jint flags) {
    std::string dir = to_utf8(env, backend_dir), enc = to_utf8(env, encoder), lm = to_utf8(env, llm);
    if (env->ExceptionCheck()) return 0;
    char err[512] = {0};
    fa_ctx *c = nullptr;
    try {
        c = fa_open(dir.c_str(), enc.c_str(), lm.c_str(), threads, (uint64_t)cpu_mask, (uint32_t)flags, err, sizeof err);
    } catch (const std::exception &e) {
        snprintf(err, sizeof err, "%s", e.what());
    } catch (...) {
        snprintf(err, sizeof err, "unknown error");
    }
    if (!c) env->ThrowNew(env->FindClass("java/lang/IllegalStateException"), err[0] ? err : "fa_open failed");
    return reinterpret_cast<jlong>(c);
}

JNIEXPORT void JNICALL Java_org_fcitx_fcitx5_android_funasr_FunAsr_nativeClose(JNIEnv *, jclass, jlong p) { fa_close(ctx(p)); }

JNIEXPORT jobject JNICALL Java_org_fcitx_fcitx5_android_funasr_FunAsr_nativeTick(
    JNIEnv *env, jclass, jlong p, jfloatArray pcm, jint offset, jint n, jint keep, jint max_tokens, jboolean final_) {
    return jni_guarded<jobject>(env, [&]() -> jobject {
        std::vector<float> a = samples(env, pcm, offset, n);
        if (env->ExceptionCheck()) return nullptr;
        std::vector<char> out(kOut);
        fa_stats st{};
        int32_t r = fa_guarded([&] { return fa_tick(ctx(p), a.data(), n, keep, max_tokens, final_ ? 1 : 0, out.data(), kOut, &st); });
        return result(env, out.data(), r, st);
    });
}

JNIEXPORT void JNICALL Java_org_fcitx_fcitx5_android_funasr_FunAsr_nativePartEnd(JNIEnv *, jclass, jlong p) {
    try {
        fa_part_end(ctx(p));
    } catch (...) {
    }
}

JNIEXPORT jobject JNICALL Java_org_fcitx_fcitx5_android_funasr_FunAsr_nativeDecodeWhole(
    JNIEnv *env, jclass, jlong p, jfloatArray pcm, jint offset, jint n, jstring draft, jobjectArray banned,
    jobjectArray hotwords, jint max_tokens) {
    return jni_guarded<jobject>(env, [&]() -> jobject {
        std::vector<float> a = samples(env, pcm, offset, n);
        std::string d = draft ? to_utf8(env, draft) : std::string();
        std::vector<std::string> bs = strings(env, banned), hs = strings(env, hotwords);
        if (env->ExceptionCheck()) return nullptr;
        std::vector<const char *> bp, hp;
        for (auto &s : bs) bp.push_back(s.c_str());
        for (auto &s : hs) hp.push_back(s.c_str());
        std::vector<char> out(kOut);
        fa_stats st{};
        int32_t r = fa_guarded([&] {
            return fa_decode_whole(ctx(p), a.data(), n, draft ? d.c_str() : nullptr, bp.data(), (int32_t)bp.size(),
                                   hp.data(), (int32_t)hp.size(), max_tokens, out.data(), kOut, &st);
        });
        return result(env, out.data(), r, st);
    });
}

JNIEXPORT jobject JNICALL Java_org_fcitx_fcitx5_android_funasr_FunAsr_nativeDecodeSeam(
    JNIEnv *env, jclass, jlong p, jfloatArray pcm, jint offset, jint n, jstring prefix, jstring draft,
    jobjectArray banned, jobjectArray hotwords, jint max_tokens) {
    return jni_guarded<jobject>(env, [&]() -> jobject {
        std::vector<float> a = samples(env, pcm, offset, n);
        std::string f = prefix ? to_utf8(env, prefix) : std::string();
        std::string d = draft ? to_utf8(env, draft) : std::string();
        std::vector<std::string> bs = strings(env, banned), hs = strings(env, hotwords);
        if (env->ExceptionCheck()) return nullptr;
        std::vector<const char *> bp, hp;
        for (auto &s : bs) bp.push_back(s.c_str());
        for (auto &s : hs) hp.push_back(s.c_str());
        std::vector<char> out(kOut);
        fa_stats st{};
        int32_t r = fa_guarded([&] {
            return fa_decode_seam(ctx(p), a.data(), n, f.c_str(), draft ? d.c_str() : nullptr, bp.data(),
                                  (int32_t)bp.size(), hp.data(), (int32_t)hp.size(), max_tokens, out.data(), kOut, &st);
        });
        return result(env, out.data(), r, st);
    });
}

JNIEXPORT jintArray JNICALL Java_org_fcitx_fcitx5_android_funasr_FunAsr_nativeThreads(JNIEnv *env, jclass, jlong p) {
    return jni_guarded<jintArray>(env, [&]() -> jintArray {
        int32_t tids[64];
        const int32_t n = fa_threads(ctx(p), tids, 64);
        jintArray a = env->NewIntArray(n);
        if (a) env->SetIntArrayRegion(a, 0, n, reinterpret_cast<const jint *>(tids));
        return a;
    });
}

JNIEXPORT void JNICALL Java_org_fcitx_fcitx5_android_funasr_FunAsr_nativeAbort(JNIEnv *, jclass, jlong p) { fa_abort(ctx(p)); }

JNIEXPORT void JNICALL Java_org_fcitx_fcitx5_android_funasr_FunAsr_nativeResetAbort(JNIEnv *, jclass, jlong p) {
    fa_reset_abort(ctx(p));
}

}  // extern "C"
