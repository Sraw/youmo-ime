/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.utils

import android.app.Activity
import android.content.ContextWrapper
import android.content.res.Configuration
import android.content.res.Resources
import android.view.Display
import org.fcitx.fcitx5.android.FcitxApplication
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "w900dp-h600dp-land")
class DeviceInfoTest {

    // a tablet held turned, the log page half of a split screen: the keyboard is 横屏 all the same, and the report says so
    @Test
    fun theKeyboardsLandscapeIsTheDisplaysNotThePagesWindow() {
        Robolectric.buildActivity(Activity::class.java).setup().use { controller ->
            val activity = controller.get()
            val half = Configuration(activity.resources.configuration).apply {
                screenWidthDp = 400
                orientation = Configuration.ORIENTATION_PORTRAIT
            }
            val halfRes = activity.createConfigurationContext(half).resources
            val page = object : ContextWrapper(activity) {
                override fun getResources(): Resources = halfRes

                // Robolectric's activity context is no visual one to Context.getDisplay (it throws); a real activity's is
                @Suppress("DEPRECATION")
                override fun getDisplay(): Display = activity.windowManager.defaultDisplay
            }
            val report = DeviceInfo.get(page)
            assertTrue(report, "Window width: 400 dp, keyboard landscape: true" in report)
        }
    }

    // the exported log says which packs and voice a tester has (their startup line is often gone), never what was typed
    @Test
    fun theHeaderNamesThePacksTheVoiceAndItsSettings() {
        val section = DeviceInfo.voiceSection(
            { "text text v1 (format 1), voice fun v1 (format 2)" }, { "fun" }, { "endMark=Auto" }, { "hwcaps=asimddp variant=not opened in this process" },
        )
        assertEquals(
            "--------- Packs & Voice\nPacks: text text v1 (format 1), voice fun v1 (format 2)\nVoice engine: enhanced (fun)\n" +
                "Voice settings: endMark=Auto\nVoice CPU: hwcaps=asimddp variant=not opened in this process\n",
            section,
        )
        assertTrue(DeviceInfo.voiceSection({ "" }, { "xasr" }, { "" }, { "" }).contains("Voice engine: base (xasr)\n"))
        assertTrue(DeviceInfo.voiceSection({ "" }, { null }, { "" }, { "" }).contains("Voice engine: none\n"))
        // a part failing to read is said so, the log still exported
        val broken = DeviceInfo.voiceSection({ error("no shelf") }, { null }, { "endMark=Auto" }, { "" })
        assertTrue(broken, "Packs: unreadable (IllegalStateException)\n" in broken && "Voice settings: endMark=Auto" in broken)
    }

    @Test
    fun theCpusFeaturesAreThoseTheVariantsAreChosenBy() {
        // an 8 Gen 3's first line as its kernel writes it, cut short: SVE2 and i8mm, no SME
        val gen3 = "processor\t: 0\nBogoMIPS\t: 38.40\nFeatures\t: fp asimd aes pmull fphp asimdhp asimddp sve i8mm bf16 sve2 svei8mm\n" +
            "processor\t: 1\nFeatures\t: fp\n"
        assertEquals("asimddp,fphp,asimdhp,i8mm,bf16,sve,sve2", DeviceInfo.hwcaps(gen3))
        assertEquals("unknown", DeviceInfo.hwcaps("processor\t: 0\n"))
        // a Cortex-A53's: none of them
        assertEquals("none", DeviceInfo.hwcaps("processor\t: 0\nFeatures\t: fp asimd evtstrm aes pmull sha1 sha2 crc32 cpuid\n"))
    }

    @Test
    fun theWholeHeaderHasTheSection() {
        Robolectric.buildActivity(Activity::class.java).setup().use { controller ->
            val activity = controller.get()
            val page = object : ContextWrapper(activity) {
                @Suppress("DEPRECATION")
                override fun getDisplay(): Display = activity.windowManager.defaultDisplay
            }
            val report = DeviceInfo.get(page, packs = { "text missing, voice missing" }, engine = { null })
            assertTrue(report, "--------- Packs & Voice\nPacks: text missing, voice missing\n" in report && "\nVoice settings: " in report)
        }
    }
}
