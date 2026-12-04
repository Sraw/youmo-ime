/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.engine.InputMethodCatalog.CHAIZI_DATA
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.EMOJI_DATA
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.PINYIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.READS_PINYIN_DATA
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.SHUANGPIN
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.STROKE
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.T9
import org.fcitx.fcitx5.android.engine.InputMethodCatalog.TABLES
import org.fcitx.fcitx5.android.engine.english.EnglishData
import org.fcitx.fcitx5.android.engine.english.EnglishSession
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.session.Session
import org.fcitx.fcitx5.android.engine.user.UserModel
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.Executor

/** The field as [Engines] hears of it: the text before the cursor told to keyboards, and the starting input method's data warmed ahead on [warmUps]. Once per [Engines]; on its thread. */
internal class FieldContext(
    private val assets: EngineAssets,
    private val warmUps: Executor,
    private val settings: () -> EngineSettings,
    private val learner: LearningFacade,
    private val madeUser: () -> UserModel?,
    private val english: EnglishLexicon,
    private val tables: TableRegistry,
    private val keyboards: Map<String, Keyboard>,
    private val sessions: Map<String, Session>,
    private val pairs: () -> Map<String, KeyboardPair>,
) {
    // English's data is read once and kept: warmed up once
    private var englishWarmedUp = false

    // pinyin's data and word index, read once in the background
    private var pinyinWarmedUp = false

    // aside sources (EMOJI_DATA, CHAIZI_DATA, READINGS_ASIDE) already warmed
    private val asideWarmedUp = HashSet<String>()

    // 拆字 tables handed to a warm-up that has not ended: not handed again meanwhile. Let go by the warm-up's thread
    private val partsQueued: MutableSet<Pair<NineKeyLetters, ShuangpinScheme?>> = ConcurrentHashMap.newKeySet()

    /** See [Engines.context]. */
    fun context(
        im: String,
        before: String,
        learning: Boolean,
        cleared: Boolean,
        started: Boolean,
        after: String?,
        selected: Boolean,
        said: Boolean,
    ): Boolean {
        // a new typing day's counts are made here, not on a key (HabitCounts.settle)
        learner.settle()
        if (im == STROKE) assets.wantStrokes() else dropStrokes()
        if (im in READS_PINYIN_DATA || im in TABLES) warmUpPinyin(im)
        // 长句联想's trees made or brought up to date at any report of the field, not at the first key (27 ms of it at
        // 100 000 imports on an emulator); not thread-safe, so on this thread, and only once the model is made: making it reads pinyin's data
        if (learning && im in LONG_IMS && learner.useHabits) madeUser()?.longs?.let { it.mineLong(); it.importLong() }
        // 中英混输 looks up English words at the first key (LatinSync): index them before it
        if (im in LATIN_IMS && !englishWarmedUp && latinAsksEnglish()) warmUpEnglish()
        // code the user's words before the first key, which would otherwise start it
        if (im in TABLES) tables.prepare(settings().tableOf(im))
        var offers = false
        val pairs = pairs()
        // pinyin's and 双拼's through their pairs, below
        for ((name, keyboard) in keyboards.asSequence().filter { (n, _) -> pairs.values.none { it.holds(n) } }) {
            // only [im]'s: another's candidates would stay shown where nothing resets them
            val shows = keyboard.context(before, learning, cleared, started, after, selected, offers = name == im, said = said)
            if (name == im && shows && sessions[name] is EnglishSession) offers = true
        }
        for ((name, pair) in pairs) pair.context(before, learning, cleared, started, after, selected, offers = im == name, said = said)
        return offers
    }

    // 笔画's ranks and word buckets are megabytes a low-memory phone wants back: made again as it returns
    private fun dropStrokes() {
        asideWarmedUp -= STROKES_ASIDE
        assets.dropStrokes()
    }

    // English's keys and word index take hundreds of ms on a phone: built off-thread before the first key needs them
    private fun latinAsksEnglish() = settings().latinWords && learner.useHabits && english.user().words.isNotEmpty()

    /** English's data, its warm-up started the first time. */
    fun warmUpEnglish(): EnglishData? = assets.englishData.also { data ->
        if (data != null && !englishWarmedUp) {
            englishWarmedUp = true
            warmUps.execute(WarmUp(listOf(WarmUp.Step(WarmUp.ENGLISH, data::warmUp)), quiet = false))
        }
    }

    // for input methods reading pinyin data (incl. tables via TableLanguage): read and index its 270k words off
    // the fcitx thread before the first key, so English-only users neither wait nor hold them. Failures are
    // dropped quietly (lazies unset): the session rereads on the fcitx thread, which reports to the addon.
    // Plus the aside sources [im] shows; parts for full pinyin's u and 双拼's U, readings only in full pinyin
    private fun warmUpPinyin(im: String) {
        val settings = settings()
        val aside = HashSet<String>()
        if (settings.emoji) aside += EMOJI_DATA
        val chaizi = settings.chaizi && (im == PINYIN || im == SHUANGPIN)
        if (chaizi) aside += CHAIZI_DATA
        // queued, or built and not since pushed out by another scheme's tables
        val parts = (if (chaizi) partsKeys(im, settings) else emptyList()).filterNot { it in partsQueued || assets.keyedPartsBuilt(it.first, it.second) }
        partsQueued += parts
        if (im == PINYIN) aside += READINGS_ASIDE
        if (im == STROKE) aside += STROKES_ASIDE
        val latin = latinKeys(im, settings).filter { LATIN_ASIDE + it.tag() !in asideWarmedUp }
        aside += latin.map { LATIN_ASIDE + it.tag() }
        aside -= asideWarmedUp
        if (pinyinWarmedUp && aside.isEmpty() && parts.isEmpty()) return
        pinyinWarmedUp = true
        asideWarmedUp += aside
        val steps = ArrayList<WarmUp.Step>()
        steps += WarmUp.Step(WarmUp.PINYIN_WORDS) { assets.pinyinData.wordIndex }
        if (latin.isNotEmpty()) steps += WarmUp.Step(WarmUp.LATIN_KEYS) { latin.forEach(assets.latinWords::warmUp) }
        steps += WarmUp.Step(WarmUp.CHAR_SYLLABLES) { assets.charSyllables }
        if (EMOJI_DATA in aside) steps += WarmUp.Step(WarmUp.EMOJI) { assets.warmUpAside(emoji = true, chaizi = false, charReadings = false) }
        if (CHAIZI_DATA in aside) steps += WarmUp.Step(WarmUp.CHAIZI) { assets.warmUpAside(emoji = false, chaizi = true, charReadings = false) }
        if (parts.isNotEmpty()) steps += WarmUp.Step(WarmUp.CHAIZI_KEYS) { assets.warmUpKeyedParts(parts) }
        if (STROKES_ASIDE in aside) steps += WarmUp.Step(WarmUp.STROKES) { assets.warmUpStrokes() }
        if (READINGS_ASIDE in aside) steps += WarmUp.Step(WarmUp.CHAR_READINGS) { assets.warmUpAside(emoji = false, chaizi = false, charReadings = true) }
        // ended, not built: a table built and pushed out before the next field start is handed again then
        warmUps.execute(WarmUp(steps, quiet = true) { partsQueued -= parts })
    }

    // the keys pinyin finds Latin words by (SessionFactory), their tries built here and not at the first key;
    // pinyin's and 双拼's keyed keyboards are only known by a key, so all of them. 乱序17's own keyboard types letters
    private fun latinKeys(im: String, s: EngineSettings): List<NineKeyLetters> = when {
        !s.latinWords -> emptyList()
        im == T9 -> listOf(s.nineKeys)
        else -> keyedKeys(im, s)
    }

    // pinyin's and 双拼's keyed keyboards, the nine keys by the user's letters. 乱序17's own keyboard types letters
    private fun keyedKeys(im: String, s: EngineSettings): List<NineKeyLetters> = when {
        im == PINYIN -> listOfNotNull(s.nineKeys, NineKeyLetters.G14, NineKeyLetters.G18, s.ownKeyboard)
        im == SHUANGPIN && ImKeyboards.ownKeyboard(s.scheme) -> emptyList()
        im == SHUANGPIN -> listOfNotNull(NineKeyLetters.G18, NineKeyLetters.G14.takeIf { ImKeyboards.has14(s.scheme) }, NineKeyLetters.NINE_SP)
        else -> emptyList()
    }

    // the 拆字 tables of the same keyboards (SessionFactory), 双拼's in its scheme too
    private fun partsKeys(im: String, s: EngineSettings): List<Pair<NineKeyLetters, ShuangpinScheme?>> =
        keyedKeys(im, s).map { it to s.scheme.takeIf { im == SHUANGPIN } }

    internal companion object {
        // an [asideWarmedUp] key beside the data file names, not the step's name (WarmUp.CHAR_READINGS)
        private const val READINGS_ASIDE = "char readings"
        private const val STROKES_ASIDE = "strokes"

        // with the keyboard's tag: each keyboard's Latin keys once
        private const val LATIN_ASIDE = "latin keys "

        /** The input methods typing 中英混输's Latin words, on every keyboard of theirs. */
        val LATIN_IMS = setOf(PINYIN, SHUANGPIN)

        // PinyinSession's, which offer 长句联想
        private val LONG_IMS = setOf(PINYIN, SHUANGPIN, T9)
    }
}
