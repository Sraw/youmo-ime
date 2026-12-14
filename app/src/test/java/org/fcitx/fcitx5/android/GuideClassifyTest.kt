/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android

import android.content.Context
import androidx.core.content.edit
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.ffi.InternalException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment

/** A start judges once whether this is a new install (the full guide) or an upgrade (the version intros). */
@RunWith(RobolectricTestRunner::class)
class GuideClassifyTest {

    @get:Rule
    val folder = TemporaryFolder()

    private val sp = RuntimeEnvironment.getApplication().getSharedPreferences("guide-classify-test", Context.MODE_PRIVATE)

    private val engine get() = folder.root.resolve("files/engine")
    private val packs get() = folder.root.resolve("de/packs")

    @Before
    fun empty() {
        sp.edit { clear() }
        folder.root.resolve("files").mkdirs()
        folder.root.resolve("de").mkdirs()
    }

    // locked, the credential-encrypted files are not asked for at all
    private fun judge(prefs: AppPrefs, directBoot: Boolean = false) =
        FcitxApplication.judgeGuide(prefs, directBoot, { check(!directBoot); engine }, { check(!directBoot); packs }, NEWEST)

    @Test
    @Uat("GD-05")
    fun aNewInstallTakesTheGuideAndHasSeenThisVersion() {
        val prefs = AppPrefs(sp)
        judge(prefs)
        assertTrue(prefs.internal.guidePending.getValue())
        assertEquals(NEWEST, prefs.internal.guideState().introSeen)
    }

    @Test
    @Uat("GD-12", "GD-14")
    fun anyOfThreeSignsIsAnUpgrade() = assertRows(
        "a 0.6 user's preferences" to { upgrade { sp.edit { putBoolean("first_run", false) } } },
        // first_run is written by the engine's first start: packs imported before it still had data
        "a resource pack with first_run still true" to {
            upgrade {
                sp.edit { putBoolean("first_run", true) }
                packs.resolve("text").mkdirs()
            }
        },
        "the engine's directory" to { upgrade { engine.mkdirs() } },
    )

    private fun upgrade(sign: () -> Unit) {
        sp.edit { clear() }
        engine.deleteRecursively()
        packs.deleteRecursively()
        sign()
        val prefs = AppPrefs(sp)
        judge(prefs)
        assertFalse(prefs.internal.guidePending.getValue())
        assertEquals("", prefs.internal.guideState().introSeen)
    }

    /** The engine's library missing: nothing judged nor written, judged at the next start that has it. */
    @Test
    fun withoutTheEngineNothingIsJudged() {
        val prefs = AppPrefs(sp)
        FcitxApplication.judgeGuide(prefs, false, { engine }, { packs }, NEWEST) { _, _, _ -> throw UnsatisfiedLinkError("no libyoumo_engine_ffi.so") }
        assertFalse(sp.contains(prefs.internal.introSeen.key))
        assertFalse(prefs.internal.guidePending.getValue())
        judge(prefs)
        assertTrue(prefs.internal.guidePending.getValue())
    }

    /** A panic in the judgement (uniffi's InternalException) as the library missing: the start goes on, nothing judged. */
    @Test
    fun aPanicInTheEngineJudgesNothing() {
        val prefs = AppPrefs(sp)
        FcitxApplication.judgeGuide(prefs, false, { engine }, { packs }, NEWEST) { _, _, _ -> throw InternalException("panicked") }
        assertFalse(sp.contains(prefs.internal.introSeen.key))
        assertFalse(prefs.internal.guidePending.getValue())
        judge(prefs)
        assertTrue(prefs.internal.guidePending.getValue())
    }

    /** Before the first unlock nothing is read nor written; the unlocked start judges by what it has. */
    @Test
    @Uat("GD-16")
    fun directBootWritesNothingAndTheUnlockedStartJudges() {
        val prefs = AppPrefs(sp)
        judge(prefs, directBoot = true)
        assertNull(prefs.internal.guideState().introSeen)
        assertFalse(sp.contains("guide_pending"))
        assertFalse(sp.contains("first_run"))
        judge(prefs)
        assertTrue(prefs.internal.guidePending.getValue())
    }

    /** Enabled and typed in before the app was opened: the keyboard's start judged it new, its engine files come after. */
    @Test
    @Uat("GD-05")
    fun judgedOnceWhatAppearsLaterChangesNothing() {
        val prefs = AppPrefs(sp)
        judge(prefs)
        engine.mkdirs()
        prefs.internal.firstRun.setValue(false)
        judge(prefs)
        assertTrue(prefs.internal.guidePending.getValue())
        assertEquals(NEWEST, prefs.internal.guideState().introSeen)
    }

    @Test
    @Uat("GD-14")
    fun anUpgradeStaysOneWhenItsIntrosAreSeen() {
        sp.edit { putBoolean("first_run", false) }
        val prefs = AppPrefs(sp)
        judge(prefs)
        prefs.internal.introSeen.setValue(NEWEST)
        judge(prefs)
        assertFalse(prefs.internal.guidePending.getValue())
        assertEquals(NEWEST, prefs.internal.guideState().introSeen)
    }

    @Test
    @Uat("GD-15")
    fun clearedDataIsANewInstall() {
        sp.edit { putBoolean("first_run", false) }
        engine.mkdirs()
        judge(AppPrefs(sp))
        // pm clear: the preferences and the files gone
        sp.edit { clear() }
        engine.deleteRecursively()
        val prefs = AppPrefs(sp)
        judge(prefs)
        assertTrue(prefs.internal.guidePending.getValue())
    }

    private companion object {
        const val NEWEST = "0.7.0"
    }
}
