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
