/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.utils

import android.content.Context
import android.content.res.Configuration
import android.graphics.Point
import android.os.Build
import androidx.annotation.VisibleForTesting
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.core.CoreLog
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import org.fcitx.fcitx5.android.input.voice.FunEngine
import org.fcitx.fcitx5.android.input.voice.VoiceEngine
import java.io.File

// Adapted from https://gist.github.com/hendrawd/01f215fd332d84793e600e7f82fc154b
object DeviceInfo {
    // the packs read by default: a test passes its own, as the shelf's first read starts a tidy thread
    fun get(
        context: Context,
        packs: () -> String = { PackStore.summary() },
        engine: () -> String? = { VoiceEngine.engine() },
    ) = buildString {
        appendLine("--------- Device Info")
        appendLine("OS Name: ${Build.DISPLAY}")
        appendLine("OS Version: ${System.getProperty("os.version")} (${Build.VERSION.INCREMENTAL})")
        appendLine("OS API Level: ${Build.VERSION.SDK_INT}")
        appendLine("Device: ${Build.DEVICE}")
        appendLine("Model (product): ${Build.MODEL} (${Build.PRODUCT})")
        appendLine("Manufacturer: ${Build.MANUFACTURER}")
        appendLine("Tags: ${Build.TAGS}")
        @Suppress("DEPRECATION") // we really want the physical display size
        val size = Point().also {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                context.display
            } else {
                context.windowManager.defaultDisplay
            }.getRealSize(it)
        }
        appendLine("Screen Size: ${size.x} x ${size.y}")
        val metrics = context.resources.displayMetrics
        appendLine("Screen Density: ${metrics.density}")
        appendLine(
            "Screen orientation: ${
                when (context.resources.configuration.orientation) {
                    Configuration.ORIENTATION_PORTRAIT -> "Portrait"
                    Configuration.ORIENTATION_LANDSCAPE -> "Landscape"
                    Configuration.ORIENTATION_UNDEFINED -> "Undefined"
                    else -> "Unknown"
                }
            }"
        )
        // 横屏 as the keyboard has it (a foldable's inner screen and a tablet are, held either way): the display's, as
        // the input method's window is, not this page's window, half the display in a split screen
        appendLine(
            "Window width: ${context.resources.configuration.screenWidthDp} dp, " +
                "keyboard landscape: ${KeyboardArea.landscape(KeyboardArea.displayContext(context))}",
        )
        appendLine("--------- Package Info")
        val pkgInfo = context.packageManager.getPackageInfo(context.packageName, 0)
        appendLine("Package Name: ${pkgInfo.packageName}")
        appendLine("Version Code: ${pkgInfo.versionCodeCompat}")
        appendLine("Version Name: ${pkgInfo.versionName}")
        appendLine("--------- Build Info")
        appendLine("Build Type: ${BuildConfig.BUILD_TYPE}")
        appendLine("Commit Time: ${iso8601UTCDateTime(BuildConfig.BUILD_TIME)}")
        appendLine("Build Git Hash: ${BuildConfig.BUILD_GIT_HASH}")
        // the startup's `packs:` line is often gone from the buffer by the time a log is exported
        append(voiceSection(packs, engine, ::voiceSettings, ::cpu))
    }

    private fun voiceSettings(): String {
        val keyboard = AppPrefs.getInstance().keyboard
        return "endMark=${keyboard.voiceEndMark.getValue()} pausePlayback=${keyboard.voicePausePlayback.getValue()} " +
            "sensitivity=${keyboard.voiceSensitivity.getValue()} marksAsSpaces=${keyboard.voiceMarksAsSpaces.getValue()} " +
            "unitSymbols=${keyboard.voiceUnitSymbols.getValue()} spaceLongPress=${keyboard.spaceKeyLongPressBehavior.getValue()} " +
            "askRemember=${AppPrefs.getInstance().internal.voiceAskRemember.getValue()} verboseLog=${CoreLog.verbose}"
    }

    /** Settings and packs only, never anything typed; a part that cannot be read says so, the rest of the log still exported. */
    @VisibleForTesting
    internal fun voiceSection(packs: () -> String, engine: () -> String?, settings: () -> String, cpu: () -> String) = buildString {
        appendLine("--------- Packs & Voice")
        appendLine("Packs: ${read(packs)}")
        appendLine(
            "Voice engine: ${read {
                when (val e = engine()) {
                    VoiceEngine.FUN -> "enhanced (fun)"
                    VoiceEngine.XASR -> "base (xasr)"
                    null -> "none"
                    else -> e
                }
            }}",
        )
        appendLine("Voice settings: ${read(settings)}")
        appendLine("Voice CPU: ${read(cpu)}")
    }

    // the enhanced voice's CPU backend once it opened; before, the kernel's feature flags the variants are chosen by
    private fun cpu(): String = FunEngine.cpu ?: "hwcaps=${hwcaps(File("/proc/cpuinfo").readText())} variant=not opened in this process"

    /** Of the CPU's features (the first Features line), those the CPU backend variants and their kernels tell apart. */
    @VisibleForTesting
    internal fun hwcaps(cpuinfo: String): String {
        val features = cpuinfo.lineSequence().firstOrNull { it.startsWith("Features") }?.substringAfter(':')?.trim()?.split(' ')?.toSet()
            ?: return "unknown"
        // an ARMv8.0 core has none: said so, not an empty field that reads like a failed read
        return HWCAPS.filter { it in features }.joinToString(",").ifEmpty { "none" }
    }

    private val HWCAPS = listOf("asimddp", "fphp", "asimdhp", "i8mm", "bf16", "sve", "sve2", "sme", "sme2")

    @Suppress("TooGenericExceptionCaught")
    private fun read(part: () -> String): String = try {
        part()
    } catch (e: Exception) {
        "unreadable (${e.javaClass.simpleName})"
    }
}