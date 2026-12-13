# Add project specific ProGuard rules here.
# You can control the set of applied configuration files using the
# proguardFiles setting in build.gradle.
#
# For more details, see
#   http://developer.android.com/guide/developing/tools/proguard.html

# disable obfuscation
-dontobfuscate

# Keep JNI interface
-keep class org.fcitx.fcitx5.android.core.* { *; }

# sherpa-onnx's JNI (voice input, lib/sherpa-onnx) reads its config classes' fields by name
-keep class com.k2fsa.sherpa.onnx.** { *; }

# the Rust engine's bindings (lib/engine-binding): JNA finds the generated classes' fields, callbacks and natives by
# reflection and by name, JniDoor's and VoiceDoor's natives are bound by name (RegisterNatives: a missing one fails
# JNI_OnLoad, the whole library); JNA's desktop parts are never reached on Android
-keep class com.sun.jna.** { *; }
-keepclassmembers class * extends com.sun.jna.** { public *; }
-keep class org.fcitx.fcitx5.android.engine.rs.** { *; }
-dontwarn java.awt.**

# Fun-ASR's JNI (lib/funasr) makes its results through this constructor
-keep class org.fcitx.fcitx5.android.funasr.FunAsr$Result { <init>(...); }

# Keep dependency magic
-keep class ** extends org.mechdancer.dependency.Component {
    int hashCode();
    boolean equals(java.lang.Object);
}

# remove kotlin null checks
-processkotlinnullchecks remove

# Preserve the line number information for
# debugging stack traces.
-keepattributes SourceFile,LineNumberTable

# If you keep the line number information, uncomment this to
# hide the original source file name.
#-renamesourcefileattribute SourceFile
