/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ZhuyinKeys
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.stroke.StrokeKeys
import kotlin.math.roundToInt

/** The androidengine addon's events, numbered as androidengine_public.h. */
object EngineEvent {
    /** Argument: the code point. */
    const val CHAR = 0
    const val BACKSPACE = 1
    const val ENTER = 2
    const val ESCAPE = 3
    const val PAGE_UP = 4
    const val PAGE_DOWN = 5

    /** Argument: index among all candidates. */
    const val PICK = 6

    /** Cursor moved or input method left: input ends; with [RESET_DROP], what is shown is dropped (清除). */
    const val RESET = 7

    /** [RESET]'s argument: drop what is shown, handwriting's too. */
    const val RESET_DROP = 1

    /** Argument: fcitx keysym. */
    const val OTHER = 8

    /** Argument: index among all candidates. */
    const val FORGET = 9

    /** Argument: index among all candidates. */
    const val PIN = 11

    /** Argument: index among all candidates. */
    const val UNPIN = 12

    /** Argument: index among all candidates. */
    const val BLOCK = 13

    /** Argument: the character the cursor goes before, in code points. */
    const val CURSOR = 14

    /** A screen key the app types itself where English suggests nothing; argument the char (`Session.ERASED`'s for Backspace) or 0: the offer is put away. */
    const val TYPED = 15

    /** A keypad character (KP_2): argument the code point; never a session key (on nine keys 2 is abc, KP_2 is 2). */
    const val KEYPAD = 16

    /** Argument: index among all candidates. */
    const val DEMOTE = 19

    /** Argument: index among all candidates. */
    const val UNDEMOTE = 20
}

/** The characters the keyboards send for what is no text: private use, each with what reads it. */
object Keyboard {
    private const val DIGITS = 10
    private const val ALPHABET = 26

    /** Private-use characters the nine keys send for an offered syllable ([Snapshot.syllables]; [syllableKey]); fcitx passes any character on, so no event is needed. U+F8C0 on are the grouped keyboards' codes. */
    val SYLLABLES = '\uE000' until '\uE000' + Action.Syllable.IDS * Action.Syllable.MAX

    /** For index [index] of list [id] ([Snapshot.syllablesId]). */
    fun syllableKey(index: Int, id: Int): Char {
        require(index in 0 until Action.Syllable.MAX && id in 0 until Action.Syllable.IDS) { "syllable $index of $id" }
        return SYLLABLES.first + id * Action.Syllable.MAX + index
    }

    /** Supplementary private-use characters the nine keys send for a letter typed as itself ([Action.Letter]; [letterKey]). */
    val LETTERS = 0xF0000 until 0xF0000 + 2 * ALPHABET

    /** [again]: the key pressed again soon ([Action.Letter]). */
    fun letterKey(letter: Char, again: Boolean): Int {
        require(letter in 'a'..'z') { "letter $letter" }
        return LETTERS.first + (if (again) ALPHABET else 0) + (letter - 'a')
    }

    /** Sent by the handwriting pad carrying what it read ([Action.Ink]); no keyboard types it otherwise. */
    const val INK = 0xF0100

    /** Sent for a glide carrying it, to commit its word ([Action.Glide]); as [INK]. */
    const val GLIDE = 0xF0101

    /** Sent after a context the session offers candidates for (English's correction tapped), to show them; as [INK]. */
    const val RECALL = 0xF0102

    /** Sent after learning changed under the input (a long press undone, a clear: LearningOp), to reread and show candidates; as [INK]. */
    const val AGAIN = 0xF0103

    /** A table's 拼 key ([Action.LookUp]); as [INK]. */
    const val LOOKUP = 0xF0104

    /** One per [StrokeKeys.STROKES] for a stroke drawn while composing (笔画筛选, [Action.Stroke]; [strokeKey]); as [INK], never text. */
    val STROKES = 0xF0110 until 0xF0110 + StrokeKeys.STROKES.length

    fun strokeKey(stroke: Char): Int {
        val i = StrokeKeys.STROKES.indexOf(stroke)
        require(i >= 0) { "stroke $stroke" }
        return STROKES.first + i
    }

    /** 展开候选's bar, read by the Rust engine alone: a stroke to filter by, in [StrokeKeys.STROKES]' order. */
    val FILTER_STROKES = 0xF0120 until 0xF0120 + StrokeKeys.STROKES.length

    /** 展开候选's bar: a tone to filter by, 1–4. */
    val FILTER_TONES = 0xF0128 until 0xF012C

    /** 展开候选's bar: lone characters only, every candidate again, the strokes and tones dropped. */
    const val FILTER_SINGLES_ON = 0xF012C
    const val FILTER_SINGLES_OFF = 0xF012D
    const val FILTER_CLEAR = 0xF012E

    /** The candidate bar's 形: an aux code typed after the pinyin, or dropped. */
    const val FILTER_AUX = 0xF012F

    /** The nine keys' characters for English ([Action.NineKey]; [nineKey]); a digit typed otherwise (hardware, number pad) stays a digit. */
    val NINE_DIGITS = 0xF0040 until 0xF0040 + 2 * DIGITS

    /** [upper] with Shift on. */
    fun nineKey(digit: Char, upper: Boolean): Int {
        require(digit in '2'..'9') { "nine key $digit" }
        return NINE_DIGITS.first + (if (upper) DIGITS else 0) + (digit - '0')
    }

    /** A letter a nine key's long press pins into English's word ([Action.NineKey]; [nineLetter]). */
    val NINE_LETTERS = 0xF0060 until 0xF0060 + 2 * ALPHABET

    /** [letter]: a to z, either case. */
    fun nineLetter(letter: Char): Int = when (letter) {
        in 'a'..'z' -> NINE_LETTERS.first + (letter - 'a')
        in 'A'..'Z' -> NINE_LETTERS.first + ALPHABET + (letter - 'A')
        else -> throw IllegalArgumentException("nine key letter $letter")
    }

    /** Pinyin's nine keys' digit codes ([pinyinNineKey]), read as digits by their session ([keyedChar]): codes, so a real digit stays a hardware or number-pad candidate pick. */
    val PINYIN_NINE = 0xF0400 until 0xF0400 + DIGITS

    /** [digit] 0 to 9 (0 and letterless keys sent only while typing). */
    fun pinyinNineKey(digit: Char): Int {
        require(digit in '0'..'9') { "nine key $digit" }
        return PINYIN_NINE.first + (digit - '0')
    }

    /** Pinyin's 18 keys ([NineKeyLetters.G18]; [pinyin18Key], taps [pinyin18Tap]), separate from 双拼's codes for the same keys; read as G18 codes ([keyedChar]). */
    val PINYIN_18 = 0xF0410 until 0xF0410 + ALPHABET

    fun pinyin18Key(code: Char): Int = PINYIN_18.first + groupIndex(NineKeyLetters.G18_BLOCK, code)

    /** 双拼's 14 keys ([NineKeyLetters.G14]; [shuangpin14Key]), separate from pinyin's; read as G14 codes ([keyedChar]). */
    val SHUANGPIN_14 = 0xF0430 until 0xF0430 + ALPHABET

    fun shuangpin14Key(code: Char): Int = SHUANGPIN_14.first + groupIndex(NineKeyLetters.G14_BLOCK, code)

    /** 注音九键's keys: groups ([zhuyinNineKey]), the tone key ([zhuyinNineTone], 0 bare), symbols from long press or 连按 ([zhuyinNineSymbol]); codes, so a ㄅ from the symbols page stays text. */
    val ZHUYIN_NINE = 0xF0450 until 0xF0450 + ZhuyinKeys.GROUPS + 1 + ZhuyinKeys.TONES + ZhuyinKeys.SYMBOLS.length

    /** [group] 0 to 10 in key order ([ZhuyinKeys.NINE]). */
    fun zhuyinNineKey(group: Int): Int {
        require(group in 0 until ZhuyinKeys.GROUPS) { "zhuyin group $group" }
        return ZHUYIN_NINE.first + group
    }

    /** [tone] 0 bare, 1 to 5 (5 轻声). */
    fun zhuyinNineTone(tone: Int): Int {
        require(tone in 0..ZhuyinKeys.TONES) { "tone $tone" }
        return ZHUYIN_NINE.first + ZhuyinKeys.GROUPS + tone
    }

    fun zhuyinNineSymbol(symbol: Char): Int = ZHUYIN_NINE.first + ZhuyinKeys.GROUPS + 1 + ZhuyinKeys.TONES + ZhuyinKeys.indexOf(symbol)

    /** 大千's keys: a symbol each ([zhuyinKey]) and the tones ([zhuyinTone]). */
    val ZHUYIN_FULL = 0xF0490 until 0xF0490 + ZhuyinKeys.SYMBOLS.length + ZhuyinKeys.TONES

    fun zhuyinKey(symbol: Char): Int = ZHUYIN_FULL.first + ZhuyinKeys.indexOf(symbol)

    /** 笔画's keys ([strokeInputKey]): the five strokes, 通配, 分词; apart from [STROKES], which pinyin reads while composing. */
    val STROKE_KEYS = 0xF04C0 until 0xF04C0 + StrokeKeys.CHARS.length

    /** 笔画's screen 0, read as the nine keys' 0 ([PINYIN_NINE]'s), not as a hardware digit. */
    const val STROKE_ZERO = 0xF04C8

    fun strokeInputKey(key: Char): Int {
        val i = StrokeKeys.CHARS.indexOf(key)
        require(i >= 0) { "stroke key $key" }
        return STROKE_KEYS.first + i
    }

    /** [tone] 1 to 5 (5 轻声). */
    fun zhuyinTone(tone: Int): Int {
        require(tone in 1..ZhuyinKeys.TONES) { "tone $tone" }
        return ZHUYIN_FULL.first + ZhuyinKeys.SYMBOLS.length + tone - 1
    }

    /** 双拼's keys on a layout's own groups ([shuangpinOwnKey]), separate from pinyin's; read as [NineKeyLetters.CUSTOM_BLOCK]'s ([keyedChar]). */
    val SHUANGPIN_OWN = 0xF04E0 until 0xF04E0 + NineKeyLetters.CUSTOM_MAX

    fun shuangpinOwnKey(code: Char): Int = SHUANGPIN_OWN.first + groupIndex(NineKeyLetters.CUSTOM_BLOCK, code)

    // each with the input method it is a keyboard of, in code order
    private val CHAIZI_KEYBOARDS = listOf(
        InputMethodCatalog.T9 to InputMethodCatalog.PINYIN,
        InputMethodCatalog.PINYIN_KEYS to InputMethodCatalog.PINYIN,
        InputMethodCatalog.PINYIN_KEYS18 to InputMethodCatalog.PINYIN,
        InputMethodCatalog.PINYIN_KEYS_OWN to InputMethodCatalog.PINYIN,
        InputMethodCatalog.SHUANGPIN_KEYS18 to InputMethodCatalog.SHUANGPIN,
        InputMethodCatalog.SHUANGPIN_KEYS14 to InputMethodCatalog.SHUANGPIN,
        InputMethodCatalog.SHUANGPIN_NINE to InputMethodCatalog.SHUANGPIN,
        InputMethodCatalog.SHUANGPIN_KEYS_OWN to InputMethodCatalog.SHUANGPIN,
    )

    /** The keyed sessions a key list's U enters 拆字 on, one [CHAIZI_U] code each. */
    val CHAIZI_SESSIONS = CHAIZI_KEYBOARDS.map { it.first }

    /** A grouped keyboard's U ([chaiziU]): 拆字 in its session with nothing typed, else the letter U. */
    val CHAIZI_U = 0xF04D0 until 0xF04D0 + CHAIZI_SESSIONS.size

    fun chaiziU(session: String): Int {
        val i = CHAIZI_SESSIONS.indexOf(session)
        require(i >= 0) { "no 拆字 on $session" }
        return CHAIZI_U.first + i
    }

    /**
     * The key list's U on a grouped keyboard of [im] whose keys send codes like [key]: its session's 拆字 code, which the
     * engine reads as the letter U where 拆字 is off; null under any other input method (英文九键), whose U is the letter.
     */
    fun chaiziU(im: String, key: Int): Int? = when (im) {
        InputMethodCatalog.PINYIN -> KeyedKeyboards.pinyinKeyed(key)
        InputMethodCatalog.SHUANGPIN -> KeyedKeyboards.shuangpinKeyed(key)
        else -> null
    }?.takeIf { it in CHAIZI_SESSIONS }?.let { chaiziU(it) }

    /** The session [codePoint] of [CHAIZI_U] is for. */
    fun chaiziSession(codePoint: Int): String = CHAIZI_SESSIONS[codePoint - CHAIZI_U.first]

    /** The input method ([InputMethodCatalog.PINYIN] or [InputMethodCatalog.SHUANGPIN]) whose keyboard sends [codePoint] of [CHAIZI_U]. */
    fun chaiziIm(codePoint: Int): String = CHAIZI_KEYBOARDS[codePoint - CHAIZI_U.first].second

    /** All keyed keyboards' codes past the BMP, the unused ones between their blocks too: swallowed, never typed. */
    val KEYED_CODES = PINYIN_NINE.first..SHUANGPIN_OWN.last

    private fun groupIndex(block: IntRange, code: Char): Int {
        require(code.code in block) { "code ${code.code} of no block $block" }
        return code.code - block.first
    }

    /** The session-input key a [KEYED_CODES] code stands for; null for any other. */
    fun keyedChar(codePoint: Int): Char? = when (codePoint) {
        in PINYIN_NINE -> '0' + (codePoint - PINYIN_NINE.first)
        in PINYIN_18 -> (NineKeyLetters.G18_BLOCK.first + (codePoint - PINYIN_18.first)).toChar()
        in SHUANGPIN_14 -> (NineKeyLetters.G14_BLOCK.first + (codePoint - SHUANGPIN_14.first)).toChar()
        in SHUANGPIN_OWN -> (NineKeyLetters.CUSTOM_BLOCK.first + (codePoint - SHUANGPIN_OWN.first)).toChar()
        in ZHUYIN_NINE -> ZhuyinKeys.nineChar(codePoint - ZHUYIN_NINE.first)
        in ZHUYIN_FULL -> ZhuyinKeys.fullChar(codePoint - ZHUYIN_FULL.first)
        in STROKE_KEYS -> StrokeKeys.CHARS[codePoint - STROKE_KEYS.first]
        STROKE_ZERO -> '0'
        in CHAIZI_U -> NineKeyLetters.CHAIZI
        else -> null
    }

    private val FIRST_CODE = NineKeyLetters.G14_BLOCK.first.toChar()
    private val LAST_CODE = NineKeyLetters.G14_BLOCK.last.toChar()

    /** Places across a key [tapKey] distinguishes; the middle one, 8, is the centre. */
    const val TAP_STEPS = 17

    /** A grouped keyboard's tap on a two-letter key, code plus place across ([tapKey]): the 14 keys' (26 × [TAP_STEPS]); pinyin's 18 keys use [TAPS_18]. Never learned or stored, so the numbering may change. */
    val TAPS = 0xF0200 until 0xF0200 + ALPHABET * TAP_STEPS

    /** As [TAPS] for pinyin's 18 keys ([pinyin18Tap]). */
    val TAPS_18 = 0xF0500 until 0xF0500 + ALPHABET * TAP_STEPS

    /** As [TAPS] and [TAPS_18] for 双拼 ([shuangpinTap]): separate blocks, so that after a switch pinyin never reads one still on its way. */
    val SHUANGPIN_TAPS = 0xF3400 until 0xF3400 + ALPHABET * TAP_STEPS
    val SHUANGPIN_TAPS_18 = 0xF3600 until 0xF3600 + ALPHABET * TAP_STEPS
    val SHUANGPIN_TAPS_NINE = 0xF3800 until 0xF3800 + 8 * TAP_STEPS

    fun pinyin18Tap(code: Char, at: Float): Int = TAPS_18.first + placed(NineKeyLetters.G18_BLOCK, code, at)

    /** 双拼's 14, 18 or nine keys', by [code]. */
    fun shuangpinTap(code: Char, at: Float): Int = when (code.code) {
        in NineKeyLetters.G18_BLOCK -> SHUANGPIN_TAPS_18.first + placed(NineKeyLetters.G18_BLOCK, code, at)
        in NineKeyLetters.NINE_SP_BLOCK -> SHUANGPIN_TAPS_NINE.first + placed(NineKeyLetters.NINE_SP_BLOCK, code, at)
        else -> SHUANGPIN_TAPS.first + placed(NineKeyLetters.G14_BLOCK, code, at)
    }

    private fun placed(block: IntRange, code: Char, at: Float): Int {
        require(!at.isNaN()) { "tap $code at $at" }
        return groupIndex(block, code) * TAP_STEPS + (at.coerceIn(0f, 1f) * (TAP_STEPS - 1)).roundToInt()
    }

    /** Places down a key [tapKey] with a y distinguishes; the middle one, 4, is the centre. */
    const val TAP_ROWS = NineKeyLetters.PLACE_ROWS

    private val FIRST_CUSTOM = NineKeyLetters.CUSTOM_BLOCK.first.toChar()
    private val LAST_CUSTOM = NineKeyLetters.CUSTOM_BLOCK.last.toChar()

    /** A layout's own keyboard's taps, code plus place across and down ([tapKey] with a y); as [TAPS], never learned or stored. */
    val PLACES = 0xF1000 until 0xF1000 + NineKeyLetters.CUSTOM_MAX * TAP_STEPS * TAP_ROWS

    /** As [PLACES] for 双拼 ([shuangpinOwnTap]): a separate block, as [SHUANGPIN_OWN] is from pinyin's codes. */
    val SHUANGPIN_PLACES = 0xF2200 until 0xF2200 + NineKeyLetters.CUSTOM_MAX * TAP_STEPS * TAP_ROWS

    /** A table's taps by [TableBoard]: apart from pinyin's and 双拼's, so a key typed before the input method changed is not read by the next. */
    private val TABLE_TAPS_18 = 0xF0700 until 0xF0700 + ALPHABET * TAP_STEPS
    private val TABLE_TAPS_14 = 0xF0900 until 0xF0900 + ALPHABET * TAP_STEPS
    val TABLE_TAPS_NINE = 0xF0B00 until 0xF0B00 + 8 * TAP_STEPS
    private val TABLE_PLACES = 0xF4000 until 0xF4000 + NineKeyLetters.CUSTOM_MAX * TAP_STEPS * TAP_ROWS

    private const val ASCII = 0x80
    private val TABLE_AS_ITSELF = 0xF5200 until 0xF5200 + TableBoard.entries.size * ASCII
    private val TABLE_LOOKUP = 0xF5400 until 0xF5400 + TableBoard.entries.size

    /** A tap on [board]'s key [code] (its group's, a digit on the nine keys) at ([x], [y]); [y] is a layout's own keys' alone. */
    fun tableTap(board: TableBoard, code: Char, x: Float = 0.5f, y: Float = 0.5f): Int = when (board) {
        TableBoard.KEYS18 -> TABLE_TAPS_18.first + placed(NineKeyLetters.G18_BLOCK, code, x)
        TableBoard.KEYS14 -> TABLE_TAPS_14.first + placed(NineKeyLetters.G14_BLOCK, code, x)
        TableBoard.NINE -> TABLE_TAPS_NINE.first + placed(NINE_LETTERED, code, x)
        TableBoard.OWN -> TABLE_PLACES.first + tapKey(code, x, y) - PLACES.first
    }

    /** ASCII [c] typed as itself on [board]: a held key's letter, a mark, 1. */
    fun tableAsItself(board: TableBoard, c: Char): Int = TABLE_AS_ITSELF.first + board.ordinal * ASCII + (c.code and 0x7F)

    fun tableLookUp(board: TableBoard): Int = TABLE_LOOKUP.first + board.ordinal

    /** A table's keyboard's code, whatever the table. */
    fun isTable(codePoint: Int): Boolean = codePoint in TABLE_AS_ITSELF || codePoint in TABLE_LOOKUP || codePoint in TABLE_PLACES ||
        codePoint in TABLE_TAPS_18 || codePoint in TABLE_TAPS_14 || codePoint in TABLE_TAPS_NINE

    // 2 to 9
    private val NINE_LETTERED = '2'.code..'9'.code

    // each block of places across a key alone, with its keyboard's codes
    private val TAPS_ACROSS = listOf(
        TAPS to NineKeyLetters.G14_BLOCK,
        TAPS_18 to NineKeyLetters.G18_BLOCK,
        SHUANGPIN_TAPS to NineKeyLetters.G14_BLOCK,
        SHUANGPIN_TAPS_18 to NineKeyLetters.G18_BLOCK,
        SHUANGPIN_TAPS_NINE to NineKeyLetters.NINE_SP_BLOCK,
        TABLE_TAPS_18 to NineKeyLetters.G18_BLOCK,
        TABLE_TAPS_14 to NineKeyLetters.G14_BLOCK,
        TABLE_TAPS_NINE to NINE_LETTERED,
    )

    fun isTap(codePoint: Int): Boolean = codePoint in PLACES || codePoint in TABLE_PLACES || codePoint in SHUANGPIN_PLACES || TAPS_ACROSS.any { codePoint in it.first }

    fun shuangpinOwnTap(code: Char, x: Float, y: Float): Int {
        require(code in FIRST_CUSTOM..LAST_CUSTOM) { "tap $code" }
        return SHUANGPIN_PLACES.first + tapKey(code, x, y) - PLACES.first
    }

    /** A tap at ([x], [y]) on [code]'s key (0–1, left to right, top to bottom) to the nearest place: [PLACES] for a layout's own, across alone for the 14 keys. Clamped first; NaN means no place, send the code. */
    fun tapKey(code: Char, x: Float, y: Float): Int {
        require((code in FIRST_CUSTOM..LAST_CUSTOM && !x.isNaN() && !y.isNaN()) || code in FIRST_CODE..LAST_CODE) { "tap $code at $x, $y" }
        if (code in FIRST_CODE..LAST_CODE) return tapKey(code, x)
        val across = (x.coerceIn(0f, 1f) * (TAP_STEPS - 1)).roundToInt()
        val down = (y.coerceIn(0f, 1f) * (TAP_ROWS - 1)).roundToInt()
        return PLACES.first + ((code - FIRST_CUSTOM) * TAP_STEPS + across) * TAP_ROWS + down
    }

    /** A tap at ([x], [y]) on the key that sends [wired] alone. */
    fun tapOn(wired: Int, x: Float, y: Float): Int {
        val code = keyedChar(wired) ?: tappedCode(wired) ?: wired.toChar()
        return when (wired) {
            in TABLE_TAPS_18 -> tableTap(TableBoard.KEYS18, code, x)
            in TABLE_TAPS_14 -> tableTap(TableBoard.KEYS14, code, x)
            in TABLE_PLACES -> tableTap(TableBoard.OWN, code, x, y)
            in PINYIN_18 -> pinyin18Tap(code, x)
            in SHUANGPIN_OWN -> shuangpinOwnTap(code, x, y)
            in SHUANGPIN_14, in NineKeyLetters.G18_BLOCK -> shuangpinTap(code, x)
            else -> tapKey(code, x, y)
        }
    }

    /** Null for any other. */
    fun tappedCode(codePoint: Int): Char? = if (isTap(codePoint)) untapped(codePoint).first else null

    /** A tap at [at] across [code]'s key, to the nearest of [TAP_STEPS]; clamped first, since just past 1 would round into the next code's places. NaN: send the code. A layout's own code: its middle row. */
    fun tapKey(code: Char, at: Float): Int {
        if (code in FIRST_CUSTOM..LAST_CUSTOM) return tapKey(code, at, 0.5f)
        require(code in FIRST_CODE..LAST_CODE && !at.isNaN()) { "tap $code at $at" }
        return TAPS.first + (code - FIRST_CODE) * TAP_STEPS + (at.coerceIn(0f, 1f) * (TAP_STEPS - 1)).roundToInt()
    }

    // a [tapKey]'s code and place: across alone ([TAPS_ACROSS]), or across and down as one (NineKeyLetters.place)
    internal fun untapped(codePoint: Int): Pair<Char, Float> {
        TAPS_ACROSS.find { codePoint in it.first }?.let { (taps, codes) ->
            val n = codePoint - taps.first
            return (codes.first + n / TAP_STEPS).toChar() to (n % TAP_STEPS).toFloat() / (TAP_STEPS - 1)
        }
        val n = codePoint - listOf(PLACES, SHUANGPIN_PLACES, TABLE_PLACES).first { codePoint in it }.first
        val across = (n / TAP_ROWS) % TAP_STEPS
        return (FIRST_CUSTOM + n / (TAP_ROWS * TAP_STEPS)) to
            NineKeyLetters.place(across.toFloat() / (TAP_STEPS - 1), (n % TAP_ROWS).toFloat() / (TAP_ROWS - 1))
    }

    /** The letter [codePoint] types for a temporary mode (quick phrase, Unicode) that reads only letters: a tap its half's letter, a grouped code its key's first letter, pinyin's nine-key code (and 笔画's 0) its digit; null for others. */
    fun typedLetter(codePoint: Int): Char? {
        if (codePoint in PINYIN_NINE || codePoint == STROKE_ZERO) return keyedChar(codePoint)
        val internal = keyedChar(codePoint)?.code ?: codePoint
        // a code alone has no side: its key's first letter
        if (!isTap(internal)) return NineKeyLetters.ofCode(internal)?.letters(internal.toChar())?.first()
        val (code, place) = untapped(internal)
        if (code.isDigit()) return code
        val letters = NineKeyLetters.ofCode(code.code) ?: return null
        val group = letters.letters(code).ifEmpty { return null }
        if (code.code !in NineKeyLetters.CUSTOM_BLOCK && !letters.weighs(code)) return group[0]
        // the letter the tap went least against, the first of ties
        return group[group.indices.minBy { letters.against(code, it, place) }]
    }
}
