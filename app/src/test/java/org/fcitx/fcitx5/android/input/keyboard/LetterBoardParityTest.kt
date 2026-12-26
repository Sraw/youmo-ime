/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.os.SystemClock
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.rs.RustMultiTap
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.runtime.TableBoard
import org.fcitx.fcitx5.android.engine.table.KeyLabels
import org.fcitx.fcitx5.android.engine.table.TableKeyboard
import org.fcitx.fcitx5.android.input.keyboard.KeyActionListener.Source
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.ui.main.settings.PlaceholderStrings
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowSystemClock
import java.io.File
import java.time.Duration

/**
 * Every press of lib/engine-rs/parity/keys/letter-board.tsv through the app's own keyboards: what the other platforms'
 * `LetterBoard` sends is what they do. contract: written by lib/engine-rs/board/tests/letter_board.rs.
 */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class LetterBoardParityTest {

    @get:Rule
    val prefs = PrefsRule()

    private val rows = File(System.getProperty("parity.dir") ?: "../lib/engine-rs/parity", "keys/letter-board.tsv").readLines().map { it.split('\t') }

    private val own = rows.single { it[0] == "own" }[1].split(',')

    @Test
    @Uat("TBL-462", "TBL-463")
    fun theSharedLetterBoardSendsWhatTheAppsKeyboardsDo() {
        val kinds = rows.groupBy { it[0] }
        assertEquals(setOf("group", "own", "run", "pick", "zhuyin", "typing", "table", "table-pick"), kinds.keys)
        for (row in rows) {
            val sent = when (row[0]) {
                "group" -> said(tapped(row[1], row[2], row[3]))
                "run" -> run(row[1], row[2])
                "pick" -> picked(row[1], row[2], row[3] == "s")
                "zhuyin" -> said(zhuyin(row[1] == "ZhuyinNine", row[2].removePrefix("action:"), row[3], row[4] == "c"))
                "typing" -> typing(row[1])
                "table" -> onTable(row[1], composing = row[3] == "c").tapped(row[2])
                "table-pick" -> said(TableOnKeys({ TABLES.getValue(row[1]).first }) {}.sent(KeyAction.HostKeyAction(row[2]), Source.Popup))
                else -> continue
            }
            assertEquals(row.toString(), row.last(), sent)
        }
    }

    private fun said(action: KeyAction?) = when (action) {
        null -> "-"
        is KeyAction.SymAction -> "U+%04X".format(if (action.sym.sym >= UNICODE) action.sym.sym - UNICODE else action.sym.sym)
        is KeyAction.HostKeyAction -> "U+%04X".format(action.act.single().code)
        is KeyAction.CommitAction -> "${action.text}<${action.replacing}"
        else -> action.toString()
    }

    private fun tapped(board: String, group: String, at: String): KeyAction {
        val letters = when (board) {
            "Own" -> NineKeyLetters.custom(own)
            "Pinyin14", "Shuangpin14" -> NineKeyLetters.G14
            else -> NineKeyLetters.G18
        }
        val code = if (board == "Own") letters.codes[own.indexOfFirst { it.replace(" ", "") == group }] else letters.key(group[0])
        val wire: (Char) -> Int = when (board) {
            "Pinyin18" -> Keyboard::pinyin18Key
            "Shuangpin14" -> Keyboard::shuangpin14Key
            else -> Char::code
        }
        // k17.xml's abc is the one group with lean="off"
        val leaning = letters.codes.filter(letters::weighs).map(letters::letters).filterNot { board == "Own" && it == "abc" }.toSet()
        val (x, y) = if (at == "-") Float.NaN to Float.NaN else at.split(' ').map(String::toFloat).let { (x, y) -> x to y }
        return GroupedKeyboard.tapped(GroupedKeyboard.code(code, wire), x, letters, leaning, y)
    }

    private fun run(board: String, presses: String): String = presses.split(' ').joinToString(" ", transform = Run(board)::press)

    /** One row of presses on one board: its multi-tap and the case its run keeps. */
    private inner class Run(private val board: String) {
        private val english = board.startsWith("EnglishNine")
        private val tap = RustMultiTap(
            when {
                board.endsWith("+400") -> 400L
                english -> 600L
                else -> 0L
            },
        )
        private val marks = if (english) emptyMap() else mapOf("," to "，", "?" to "？")
        // drawn with the first of its long press
        private val drawn = if ('~' in board) listOf("～", "@", "……") else emptyList()
        private val ones = T9Keyboard.ones(drawn.joinToString(""), drawn, marks)
        private var runUpper = false

        fun press(press: String): String {
            val (key, rest) = press.split('@')
            val time = rest.takeWhile(Char::isDigit).toLong()
            val upper = 'u' in rest
            if (key == "R") {
                tap.reset()
                return "R"
            }
            val action = KeyAction.HostKeyAction(key.removePrefix("="))
            val source = if (key.startsWith("=")) Source.Popup else Source.Keyboard
            val sent = resolve(action, source, time, rest)
            val started = english && T9Keyboard.startsLetter(sent)
            // a long press's letter is cased as picked, and the next press starts a run of its own
            if (started && source == Source.Keyboard) runUpper = upper
            val next = key.singleOrNull()?.takeIf { it in '2'..'9' && !board.startsWith("Shuangpin") }?.let { tap.peek(it, NineKeyLetters.STANDARD.letters(it), time + 100) }
            val shown = next?.let { if (!english || runUpper) it.uppercase() else it.toString() }
            return (if (sent === action && source == Source.Popup) "-" else said(sent)) + (if (started) "*" else "") + shown?.let { "?$it" }.orEmpty()
        }

        private fun resolve(action: KeyAction.HostKeyAction, source: Source, time: Long, rest: String): KeyAction {
            val composing = 'c' in rest
            return when {
                english -> T9Keyboard.resolveEnglish(action, source, tap, time, composing, 's' in rest, 'u' in rest, runUpper, ones = ones)
                board.startsWith("Shuangpin") -> T9Keyboard.resolveShuangpin(action, source, tap, time, composing, board.endsWith(";"), ones)
                else -> T9Keyboard.coded(T9Keyboard.resolve(action, source, tap, time, composing, ones = ones), composing, NineKeyLetters.STANDARD)
            }
        }
    }

    /** The rows with nothing composing and no word guessed, by the English keyboard itself: its Shift, and what its run keeps. */
    @Test
    fun englishsOwnKeyboardTypesTheRuns() {
        prefs.set(AppPrefs.getInstance().keyboard.t9EnglishTyping, T9EnglishTyping.MultiTap)
        val plain = rows.filter { r -> r[0] == "run" && r[1] == "EnglishNine" && r[2].split(' ').all { it.matches(Regex("[2-9]@[0-9]+u?")) } }
        assertTrue(plain.size >= 2)
        for (row in plain) {
            val sent = ArrayList<String>()
            val keyboard = T9Keyboard(PlaceholderStrings(RuntimeEnvironment.getApplication()), TestThemes.PixelLight, english = true, semicolon = false).apply {
                keyActionListener = KeyActionListener { action, _ -> if (action !is KeyAction.CapsAction) sent += said(action) }
                laidOut()
            }
            val start = SystemClock.uptimeMillis()
            var last = ""
            for (press in row[2].split(' ')) {
                val (key, rest) = press.split('@')
                ShadowSystemClock.advanceBy(Duration.ofMillis(start + rest.takeWhile(Char::isDigit).toLong() - SystemClock.uptimeMillis()))
                // a run keeps its case; Shift tapped within it would end it
                if ('u' in rest && key != last) keyboard.shownKeyWithId(R.id.button_caps)!!.click()
                keyboard.shownKeys().first { it.id == key }.click()
                last = key
            }
            assertEquals(row.toString(), row.last().split(' ').map { it.substringBefore('?').removeSuffix("*") }, sent)
            sent.clear()
            keyboard.shownKeys().first { it.id == "5" }.click()
            keyboard.shownKeyWithId(R.id.button_caps)!!.click()
            keyboard.shownKeys().first { it.id == "5" }.click()
            assertEquals(listOf("j<", "J<"), sent)
        }
    }

    /** 二笔's keyboards themselves, the engine having said its table reads the marks. */
    private inner class OnTable(val keyboard: BaseKeyboard) {
        private val sent = ArrayList<String>()

        init {
            keyboard.keyActionListener = KeyActionListener { action, _ -> sent += said(action) }
        }

        fun tapped(key: String): String {
            sent.clear()
            keyboard.shownKeys().first { it.id == key }.click()
            return sent.single()
        }
    }

    private val onTables = HashMap<Pair<String, Boolean>, OnTable>()

    private fun onTable(board: String, composing: Boolean) = onTables.getOrPut(board to composing) {
        EngineState.tableKeyboardState.value = TableKeyboard(InputMethodCatalog.ERBI, ";,.".toSet(), lookingUp = false, KeyLabels.NONE, null, board = TABLES.getValue(board).first)
        val keyboard = keyboardMakers({ PlaceholderStrings(RuntimeEnvironment.getApplication()) }, { TestThemes.PixelLight })
            .getValue(TABLES.getValue(board).second)(null)
        keyboard.onInputMethodUpdate(InputMethodEntry(InputMethodCatalog.ERBI, "二笔", "", "二", "zh_CN"))
        OnTable(keyboard.laidOut()).also { (keyboard as? T9Keyboard)?.show(T9State(composing = composing)) }
    }

    private fun typing(board: String): String {
        val context = PlaceholderStrings(RuntimeEnvironment.getApplication())
        val theme = TestThemes.PixelLight
        val keyboard: TypingKeys = when (board) {
            "Table18", "Table14", "TableNine" -> return typed(onTable(board, composing = false).keyboard as TypingKeys)
            "Pinyin14" -> GroupedKeyboard(context, theme).laidOut()
            "Pinyin18" -> GroupedKeyboard(context, theme, NineKeyLetters.G18, Keyboard::pinyin18Key, semicolon = false).laidOut()
            "Shuangpin14" -> GroupedKeyboard(context, theme, NineKeyLetters.G14, Keyboard::shuangpin14Key).laidOut()
            "Shuangpin18" -> GroupedKeyboard(context, theme, NineKeyLetters.G18).laidOut()
            "ZhuyinNine", "ZhuyinFull" -> ZhuyinKeyboard(context, theme, nine = board == "ZhuyinNine").laidOut()
            else -> T9Keyboard(context, theme, english = board == "EnglishNine", shuangpin = board == "ShuangpinNine", semicolon = false).laidOut()
        }
        return typed(keyboard)
    }

    private fun typed(keyboard: TypingKeys): String {
        return keyboard.typingKeys().map { (c, key) -> "${key.id}=U+%04X".format(c.code) }.distinct().sorted().joinToString(" ")
    }

    // "-": the action as it came, any keyboard's
    private fun picked(board: String, text: String, spells: Boolean): String {
        val action = KeyAction.HostKeyAction(text)
        val tap = RustMultiTap(0L)
        val sent = when (board) {
            "ZhuyinNine", "ZhuyinFull" -> ZhuyinKeyboard.resolve(action, Source.Popup, board == "ZhuyinNine")
            "PinyinNine" -> T9Keyboard.resolve(action, Source.Popup, tap, 0)
            "ShuangpinNine" -> T9Keyboard.resolveShuangpin(action, Source.Popup, tap, 0, composing = false, semicolon = false)
            "EnglishNine" -> T9Keyboard.resolveEnglish(action, Source.Popup, tap, 0, composing = false, spells = spells, upper = false)
            else -> GroupedKeyboard.resolve(action, Source.Popup, Keyboard.chaiziU(SESSIONS.getValue(board)))
        }
        return if (sent === action) "-" else said(sent)
    }

    private fun zhuyin(nine: Boolean, name: String, label: String, composing: Boolean) =
        if (name == "zhuyin-slot") ZhuyinKeyboard.slotAction(composing) else ZhuyinKeyboard.placeholder(name, label, nine)

    private companion object {
        val TABLES = mapOf(
            "Table18" to (TableBoard.KEYS18 to GroupedKeyboard.NameTable18),
            "Table14" to (TableBoard.KEYS14 to GroupedKeyboard.NameTable14),
            "TableNine" to (TableBoard.NINE to T9Keyboard.TableName),
        )
        val SESSIONS = mapOf(
            "Pinyin14" to InputMethodCatalog.PINYIN_KEYS,
            "Pinyin18" to InputMethodCatalog.PINYIN_KEYS18,
            "Own" to InputMethodCatalog.PINYIN_KEYS_OWN,
            "Shuangpin18" to InputMethodCatalog.SHUANGPIN_KEYS18,
            "Shuangpin14" to InputMethodCatalog.SHUANGPIN_KEYS14,
        )
    }
}
