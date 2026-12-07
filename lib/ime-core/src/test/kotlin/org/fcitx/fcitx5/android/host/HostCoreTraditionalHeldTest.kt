/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.data.TestCharLevels
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.platform.MemoryFiles
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.engine.runtime.Engines
import org.fcitx.fcitx5.android.engine.runtime.EnginesFixture
import org.fcitx.fcitx5.android.engine.runtime.EnginesHost
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** 繁體 output against the user's blocks: a form held back or blocked is not written, its simplified source is. */
class HostCoreTraditionalHeldTest : EnginesFixture() {

    init {
        pinyin = PinyinDataBuilder()
            .unigram("<unk>", -7f, 0f)
            .unigram("台", -2f, 0f).entry("台", intArrayOf(Syllables.id("tai")))
            .unigram("台风", -3f, 0f).entry("台风", intArrayOf(Syllables.id("tai"), Syllables.id("feng")))
            .unigram("风", -3f, 0f).entry("风", intArrayOf(Syllables.id("feng")))
            .build().toByteArray()
    }

    private val clock = VirtualHostClock(epochMillis = 1_800_000_000_000)

    private val converter = ChineseConverterTest.converter(
        phrases = mapOf("台风" to "颱風"),
        characters = mapOf("台" to "臺", "风" to "風"),
    )

    // the doors asked while candidates showed: one form at a time, and pages at once
    private var alone = 0
    private var pages = 0
    private var committing = false

    /**
     * What [keys] shows first and what a tap on it commits, 繁體 on, with [held] held back by 生僻字屏蔽 (on, the
     * characters blocked one by one) and [setUp] done to the engines first.
     */
    private fun typed(keys: String, held: String = "", setUp: (EngineDoors) -> Unit = {}): Pair<String, String> {
        val rareChars = if (held.isEmpty()) "" else "# youmo-rare-chars 1\non\t1\ngroups\tEXT\nblock\t$held\n"
        // the test's levels: the held characters are none of them listed, so 生僻字屏蔽 may block them
        charLevels = TestCharLevels.bytes.takeIf { held.isNotEmpty() }
        val engines = engines(MemoryFiles(), clock) { Engines.Additions("", "", dictionary = { null }, rareChars = rareChars) }
        setUp(engines)
        val modules = ChineseModules(
            ModuleInputs(
                PunctuationProfile.parse(""), chttransEnabled = setOf(InputMethodCatalog.PINYIN),
                converter = { converter },
                withheld = { form -> engines.withheld(form).also { if (!committing) alone++ } },
                withheldOf = { forms -> engines.withheldOf(forms).also { pages++ } },
            ),
        )
        val core = HostCore(EnginesHost(engines), clock, testProfile(), firstRun = true, modules = modules::build)
        val log = mutableListOf<HostEvent>()
        core.events += HostEvents { log += it }
        core.activate(1)
        core.setCapabilities(Capability.PREEDIT or Capability.CLIENT_UNFOCUS_COMMIT)
        core.focus(true)
        keys.forEach { core.sendKey(Key(it.code), virtual = true) }
        val shown = log.filterIsInstance<HostEvent.Candidates>().last().candidates.first().text
        committing = true
        core.select(0, shown)
        committing = false
        val committed = log.filterIsInstance<HostEvent.Commit>().single().text
        engines.close()
        return shown to committed
    }

    @Test
    @Uat("WD-68")
    fun `繁体输出 + 屏蔽 臺，打 tai 上屏 台`() {
        assertEquals("nothing held: converted", "臺" to "臺", typed("tai"))
        assertEquals("臺 held back: the source, shown as committed", "台" to "台", typed("tai", held = "臺"))
        assertEquals("臺 blocked as a word in 屏蔽的词: the same", "台" to "台", typed("tai") { it.blockWord("臺", "tai") })
    }

    @Test
    fun `a page's forms are asked of the engine at once, not one call each`() {
        assertEquals("台" to "台", typed("tai") { it.blockWord("臺", "tai") })
        assertEquals("no form asked alone while candidates showed", 0, alone)
        assertTrue("$pages pages", pages > 0)
    }

    @Test
    fun `a phrase keeps its other forms and only the held one goes back`() {
        assertEquals("颱風" to "颱風", typed("taifeng"))
        assertEquals("台風" to "台風", typed("taifeng", held = "颱"))
    }
}
