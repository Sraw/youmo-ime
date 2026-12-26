/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.annotation.SuppressLint
import android.content.Context
import android.os.SystemClock
import androidx.annotation.Keep
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.KeyStates
import org.fcitx.fcitx5.android.core.KeySym
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.ManagedPreference
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.glide.Glide
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.Touch
import org.fcitx.fcitx5.android.engine.rs.RustImKeyboards
import org.fcitx.fcitx5.android.engine.rs.RustMultiTap
import org.fcitx.fcitx5.android.engine.rs.RustNineKeyShift
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.runtime.TableBoard
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneEnvs
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneLayout
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneLayouts
import org.fcitx.fcitx5.android.input.keys.BesideOne
import org.fcitx.fcitx5.android.input.popup.PopupAction
import org.fcitx.fcitx5.android.input.scene.KeyRef
import org.fcitx.fcitx5.android.input.scene.TextBoardState
import org.fcitx.fcitx5.android.input.theme.KeyNames
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.Input
import org.fcitx.fcitx5.android.scene.engine.LetterCaseRule
import org.fcitx.fcitx5.android.scene.engine.Shift
import org.fcitx.fcitx5.android.scene.engine.Texts
import org.fcitx.fcitx5.android.scene.keys.ScrollDefaults
import org.fcitx.fcitx5.android.scene.keys.ScrollItem
import org.fcitx.fcitx5.android.scene.keys.ScrollLists
import org.fcitx.fcitx5.android.scene.look.ThemeLook

/**
 * Pinyin's digit keys send [Keyboard.pinyinNineKey] codes, since a plain digit would pick a candidate as a
 * hardware keyboard's does. A syllable goes to the engine as a character of [Keyboard.SYLLABLES] naming its
 * list; a 连按 letter as one of [Keyboard.LETTERS], typed as itself.
 */
@SuppressLint("ViewConstructor")
class T9Keyboard(
    context: Context,
    theme: Theme,
    private val letters: NineKeyLetters = NineKeyLetters.STANDARD,
    private val english: Boolean = false,
    private val shuangpin: Boolean = false,
    private val semicolon: Boolean,
    forTable: Boolean = false,
    /** `id@stamp` ([customLayout]); null for the app's. */
    private val custom: String? = null,
) : BaseKeyboard(context, theme, themeBoard = KeyNames.NINE), AutoCapsKeys, TypingKeys {

    companion object {
        const val Name = "T9"

        /** A layout of its own, so that switching between it and [Name] shows the other. */
        const val EnglishName = "T9English"

        const val ShuangpinName = "T9Shuangpin"

        const val ShuangpinPlainName = "T9ShuangpinPlain"

        const val TableName = "T9Table"

        const val LAYOUT = "nine"

        internal val ONES = listOf(",", ".", "?", "!")

        /**
         * What 1 types, as it is drawn ([label]): [nineOne], or ，。？！ as [marks] map them (no column of them beside it, a
         * theme's picture or a layout's own label).
         */
        internal fun ones(label: String?, nineOne: List<String>, marks: Map<String, String>): List<String> =
            nineOne.takeIf { it.isNotEmpty() && (label == it.joinToString("") || label != null && COMPOSING_ONE.any(label::startsWith)) } ?: ONES.map { marks[it] ?: it }

        private const val PLACES = "0123"

        // typed before the frame that takes it off the key
        private val COMPOSING_ONE = listOf("分词", "万能")

        private const val APOSTROPHE = "'"

        internal const val ENGLISH_TAP_MILLIS = 600L

        private fun T9State.offersSyllables() = composing && syllables.isNotEmpty()

        private fun sideShown(state: T9State, english: Boolean, address: AddressKeys) = ScrollLists.shown(
            kind = ScrollLists.NINE_SIDE,
            list = null,
            field = ScrollColumn.fieldOf(address),
            ime = if (english) "english" else "pinyin",
            composing = !english && state.offersSyllables(),
        )

        /** The side column as the defaults have it, for tests: the keyboard's reads the user's lists (ScrollColumns). */
        internal fun labels(
            state: T9State,
            english: Boolean = false,
            address: AddressKeys = AddressKeys.NONE,
            marks: Map<String, String> = emptyMap(),
        ): List<String> = when (val shown = sideShown(state, english, address)) {
            ScrollLists.Shown.Syllables -> state.syllables
            is ScrollLists.Shown.Category -> ScrollDefaults.of(shown.id).orEmpty().map { ScrollColumn.text(shown.id, it as ScrollItem.Text, english, marks) }
        }

        internal fun pick(
            state: T9State,
            i: Int,
            english: Boolean = false,
            address: AddressKeys = AddressKeys.NONE,
            marks: Map<String, String> = emptyMap(),
        ): KeyAction = when (val shown = sideShown(state, english, address)) {
            ScrollLists.Shown.Syllables -> syllable(state, i)
            is ScrollLists.Shown.Category -> ScrollColumn.typed(shown.id, ScrollDefaults.of(shown.id).orEmpty()[i], english, marks)!!
        }

        // the list's id: a pick shown before a key replaced the list is dropped
        private fun syllable(state: T9State, i: Int) = KeyAction.SymAction(KeySym(UNICODE + Keyboard.syllableKey(i, state.id).code), KeyStates.Virtual)

        /**
         * 1 while [composing] is the separator, or with [semicolon] (微软's) `;`, which the engine reads as
         * ing after an initial and as the separator elsewhere.
         */
        internal fun resolveShuangpin(
            action: KeyAction,
            source: KeyActionListener.Source,
            tap: RustMultiTap,
            time: Long,
            composing: Boolean,
            semicolon: Boolean,
            ones: List<String> = ONES,
        ): KeyAction {
            val key = (action as? KeyAction.HostKeyAction)?.act?.singleOrNull()
            if (source == KeyActionListener.Source.Popup || key == null || key !in '1'..'9') {
                return resolve(action, source, tap, time, composing, chaiziU = Keyboard.chaiziU(InputMethodCatalog.SHUANGPIN_NINE))
            }
            if (key == '1') {
                if (!composing) return resolve(action, source, tap, time, composing = false, ones = ones)
                tap.reset()
                if (semicolon) return KeyAction.SymAction(KeySym(UNICODE + NineKeyLetters.NINE_SP_SEMICOLON.code), KeyStates.Virtual)
                // the engine's 双拼 separates with ', a digit being no key of it
                return KeyAction.HostKeyAction("'")
            }
            tap.reset()
            return codeOf(key, (action as KeyAction.HostKeyAction).touch)
        }

        /**
         * While [typing] every digit is its code, 1 the separator; 0 and a key with no letters end the input
         * (first candidate, then the digit). A digit sent as itself would pick its numbered candidate.
         */
        internal fun coded(action: KeyAction, typing: Boolean, letters: NineKeyLetters): KeyAction {
            val key = (action as? KeyAction.HostKeyAction)?.act?.singleOrNull() ?: return action
            val code = key.isDigit() && typing || key in '2'..'9' && letters.letters(key).isNotEmpty()
            return if (code) KeyAction.SymAction(KeySym(UNICODE + Keyboard.pinyinNineKey(key)), KeyStates.Virtual, (action as KeyAction.HostKeyAction).touch) else action
        }

        /**
         * A 码表's: 1 while [typing] is a key of the code, the wildcard but in 自然码; a digit with no letters then ends the code, the first
         * candidate and the digit typed.
         */
        internal fun tableCoded(action: KeyAction, typing: Boolean, letters: NineKeyLetters, table: TableOnKeys): KeyAction {
            val key = (action as? KeyAction.HostKeyAction)?.act?.singleOrNull() ?: return action
            return when {
                key in '2'..'9' && letters.letters(key).isNotEmpty() -> {
                    val at = (action as KeyAction.HostKeyAction).touch?.let { it.dx + 0.5f } ?: 0.5f
                    KeyAction.SymAction(KeySym(UNICODE + Keyboard.tableTap(TableBoard.NINE, key, at)), KeyStates.Virtual, action.touch)
                }
                key == '1' && typing -> table.asItself(key)
                key.isDigit() && typing -> chosen(key)
                else -> action
            }
        }

        internal fun codeOf(digit: Char, touch: Touch? = null) =
            NineKeyLetters.NINE_SP.codes[digit - '2'].let { code ->
                val sent = touch?.let { Keyboard.shuangpinTap(code, it.dx + 0.5f) } ?: code.code
                KeyAction.SymAction(KeySym(UNICODE + sent), KeyStates.Virtual, touch)
            }

        internal fun lettersOn(d: Char, letters: NineKeyLetters, english: Boolean, shuangpin: Boolean) = when {
            shuangpin -> NineKeyLetters.NINE_SP.letters(NineKeyLetters.NINE_SP.codes[d - '2']).uppercase()
            english -> letters.letters(d).lowercase()
            else -> letters.letters(d).uppercase()
        }

        /** A long press's symbols go to the engine as the full keyboard's do (first candidate, then the mapped punctuation). */
        internal fun resolve(
            action: KeyAction,
            source: KeyActionListener.Source,
            tap: RustMultiTap,
            time: Long,
            composing: Boolean = false,
            letters: NineKeyLetters = NineKeyLetters.STANDARD,
            ones: List<String> = ONES,
            chaiziU: Int = Keyboard.chaiziU(InputMethodCatalog.T9),
        ): KeyAction {
            val key = (action as? KeyAction.HostKeyAction)?.act?.singleOrNull()
            if (key == '1' && source != KeyActionListener.Source.Popup && !composing) return one(tap, time, ones)
            asIs(key, source)?.let {
                tap.reset()
                // the key list's U: 拆字, or the letter where the engine has it off; its u the letter
                return if (it == 'U') KeyAction.SymAction(KeySym(UNICODE + chaiziU), KeyStates.Virtual) else chosen(it)
            }
            if (key == null || key !in '2'..'9') {
                tap.reset()
                return action
            }
            val letter = tap.press(key, letters.letters(key), time) ?: return action
            return letter(letter, again = true)
        }

        private fun asIs(key: Char?, source: KeyActionListener.Source): Char? =
            key?.takeIf { source == KeyActionListener.Source.Popup && (it in '0'..'9' || it.isAsciiLetter()) }

        private fun Char.isAsciiLetter() = this in 'a'..'z' || this in 'A'..'Z'

        // what is typed goes in first (the first candidate); never read as a key or a candidate pick
        private fun chosen(c: Char) = KeyAction.CommitAction(c.toString())

        private fun pinned(c: Char) = KeyAction.SymAction(KeySym(UNICODE + Keyboard.nineLetter(c)), KeyStates.Virtual)

        private fun letter(c: Char, again: Boolean) =
            KeyAction.SymAction(KeySym(UNICODE + Keyboard.letterKey(c, again)), KeyStates.Virtual)

        internal fun resolveEnglish(
            action: KeyAction,
            source: KeyActionListener.Source,
            tap: RustMultiTap,
            time: Long,
            composing: Boolean,
            spells: Boolean,
            upper: Boolean,
            runUpper: Boolean = upper,
            letters: NineKeyLetters = NineKeyLetters.STANDARD,
            ones: List<String> = ONES,
        ): KeyAction {
            val key = (action as? KeyAction.HostKeyAction)?.act?.singleOrNull()
            if (key == '1' && source != KeyActionListener.Source.Popup) {
                if (!composing) return one(tap, time, ones)
                tap.reset()
                return KeyAction.HostKeyAction(APOSTROPHE)
            }
            asIs(key, source)?.let {
                tap.reset()
                // a letter goes into the spelled word pinned, the rest still guessed: so a word the data lacks is learned
                return if (spells && it.isAsciiLetter()) pinned(it) else chosen(it)
            }
            if (key == null || key !in '2'..'9') {
                tap.reset()
                return action
            }
            val keyLetters = letters.letters(key).lowercase()
            if (keyLetters.isEmpty()) {
                tap.reset()
                return action
            }
            if (spells) {
                tap.reset()
                // with where it fell, for English to read it as a neighbouring digit key
                return KeyAction.SymAction(KeySym(UNICODE + Keyboard.nineKey(key, upper)), KeyStates.Virtual, (action as KeyAction.HostKeyAction).touch)
            }
            val next = tap.press(key, keyLetters, time)
            return cycled(tap, next, keyLetters) { cased(it, if (next == null) upper else runUpper) }
        }

        // the run's letters are its marks' places, a mark being more than a character where it is ……
        private fun one(tap: RustMultiTap, time: Long, ones: List<String>): KeyAction.CommitAction {
            // nothing to go round to: each press types its own
            if (tap.marks.size < 2) tap.reset()
            val next = tap.press('1', PLACES.take(tap.marks.size), time)
            if (next == null) tap.marks = ones
            val run = tap.marks
            return cycled(tap, next, PLACES, punctuation = true) { run[it - PLACES[0]] }
        }

        // [next] replaces what the run's last press committed ([MultiTap.typed]), not the letter before mapped anew
        private fun cycled(tap: RustMultiTap, next: Char?, run: String, punctuation: Boolean = false, text: (Char) -> String): KeyAction.CommitAction {
            val action = if (next == null) {
                KeyAction.CommitAction(text(run[0]), punctuation = punctuation)
            } else {
                KeyAction.CommitAction(text(next), replacing = tap.typed, punctuation = punctuation)
            }
            tap.typed = action.text
            return action
        }

        private fun cased(c: Char, upper: Boolean) = if (upper) c.uppercase() else c.toString()

        internal fun startsLetter(action: KeyAction): Boolean = when (action) {
            is KeyAction.SymAction -> action.sym.sym - UNICODE in Keyboard.NINE_DIGITS || action.sym.sym - UNICODE in Keyboard.NINE_LETTERS
            is KeyAction.HostKeyAction -> action.act.singleOrNull()?.isLetter() == true
            is KeyAction.CommitAction -> action.replacing.isEmpty() && action.text.singleOrNull()?.isLetter() == true
            else -> false
        }

        internal fun multiTapOf(setting: T9MultiTap) = RustMultiTap(setting.timeout)
    }

    override fun scrollInput() = Input(ime = if (english) "english" else "pinyin", composing = !english && columnState.offersSyllables())

    override fun sideInput() = scrollInput()

    override val columnEnglish: Boolean get() = english

    override fun columnSyllables(): List<String> = columnState.syllables

    override fun columnSaid(): List<String> = columnState.said

    override fun pickSyllable(i: Int): KeyAction = syllable(columnState, i)

    override fun typingKeys(): List<Pair<Char, KeyRef>> =
        if (shuangpin) {
            ('2'..'9').map { NineKeyLetters.NINE_SP.codes[it - '2'] to KeyRef(it.toString()) }
        } else {
            ('2'..'9').filter { letters.letters(it).isNotEmpty() }.map { it to KeyRef(it.toString()) }
        }

    private val sceneLetters: List<Pair<Char, ScenePlace>> = ('2'..'9').flatMap { d ->
        scenePlace(d.toString()).let { at -> letters.letters(d).map { it.lowercaseChar() to at } }
    }

    // English's never glides (no full keyboard's keys), nor 双拼's (it reads no glided letters)
    override val glide: GlideInput? = if (english) {
        null
    } else {
        glideInput(
            letters = { sceneLetters }, down = GlideGesture.NINE_KEYS_DOWN, enabled = { !shuangpin },
            // the 3×3 with 1, not the side columns' Shift; a stroke starts there too (a 横 along the top row starts on 1)
            writesAlso = { it.id == "1" },
        ) { path, layout ->
            // a key pressed soon after a glide is a press of its own, not 连按's next letter
            multiTap.reset()
            onAction(KeyAction.GlideAction(Glide(path, layout)))
        }
    }

    private val letterCase by AppPrefs.getInstance().keyboard.letterCase

    private val multiTapPref = AppPrefs.getInstance().keyboard.t9MultiTap

    private fun tapOf(setting: T9MultiTap) =
        if (english) RustMultiTap(setting.timeout.takeIf { it > 0 } ?: ENGLISH_TAP_MILLIS) else multiTapOf(setting)

    private var multiTap = tapOf(multiTapPref.getValue())

    @Keep
    private val multiTapListener = ManagedPreference.OnChangeListener<T9MultiTap> { _, v ->
        multiTap = tapOf(v)
    }

    private val englishTyping = AppPrefs.getInstance().keyboard.t9EnglishTyping

    private val shift = RustNineKeyShift()

    private var runUpper = false

    private var columnState = T9State()

    private var typing = false

    private fun isTypingKey(action: KeyAction) = when (action) {
        is KeyAction.HostKeyAction -> action.act.singleOrNull()?.let { it in '2'..'9' && letters.letters(it).isNotEmpty() } == true
        is KeyAction.SymAction -> (action.sym.sym - UNICODE).let { c ->
            c in Keyboard.LETTERS || c in Keyboard.TABLE_TAPS_NINE || shuangpin && (c in Keyboard.SHUANGPIN_TAPS_NINE || c in NineKeyLetters.NINE_SP_BLOCK)
        }
        else -> false
    }

    override val ownsSyllables: Boolean get() = !english

    init {
        columns.addSide()
        multiTapPref.registerOnChangeListener(multiTapListener)
        show(T9State())
    }

    private val table: TableOnKeys? = if (forTable) TableOnKeys({ TableBoard.NINE }) { canvas?.invalidateScene() } else null

    private var scope: CoroutineScope? = null

    private val ownIm get() = if (table != null) imeName else if (shuangpin) InputMethodCatalog.SHUANGPIN else InputMethodCatalog.PINYIN

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        scope = CoroutineScope(Dispatchers.Main.immediate + Job()).also { s ->
            if (english) {
                s.launch { EngineState.englishTyping.collectLatest { show(T9State(composing = it)) } }
            } else {
                s.launch {
                    // another input method answering: nothing typed on the nine keys (a filter would leave a switch's
                    // syllables shown)
                    EngineState.syllables
                        .map { if (it.im == ownIm) T9State(it.composing, it.syllables, it.id, it.said) else T9State() }
                        .collectLatest(::show)
                }
            }
        }
    }

    override fun onDetachedFromWindow() {
        scope?.cancel()
        scope = null
        super.onDetachedFromWindow()
    }

    internal fun show(state: T9State) {
        // what was typed gone (a candidate picked on the bar): the next press is a key of its own. Only then:
        // 1's punctuation resets the engine, and its next press must still be the next symbol
        val was = columnState.composing
        if (!state.composing && was) multiTap.reset()
        columnState = state
        typing = state.composing
        columns.update()
        if (state.composing != was) canvas?.invalidateScene()
    }

    // the marks of the last scene's env, so as the finger saw the key
    private var nineOne: List<String> = emptyList()

    private fun shownOnes() = ones(canvas?.shownKeys?.firstOrNull { it.actions["send"] == "1" }?.label, nineOne, keysPunctuation)

    override fun keyState() = super.keyState().copy(
        besideOne = BesideOne(AppPrefs.getInstance().internal.scrollLists.getValue(), english, ScrollColumn.fieldOf(address)),
    )

    // 1 shows what the column lacks
    override fun onAddressChanged() {
        canvas?.invalidateScene()
    }

    private fun offering(key: Char?, out: KeyAction, source: KeyActionListener.Source) =
        if (key == '1' && source != KeyActionListener.Source.Popup && out is KeyAction.CommitAction) out.copy(marks = keysPunctuation) else out

    override fun onAction(action: KeyAction, source: KeyActionListener.Source) {
        val key = (action as? KeyAction.HostKeyAction)?.act?.singleOrNull()
        val time = pressed?.takeIf { it.digit == key }?.time ?: SystemClock.uptimeMillis()
        pressed = null
        if (english) return onEnglish(action, key, source, time)
        table?.sent(action, source)?.let {
            multiTap.reset()
            return super.onAction(it, source)
        }
        val ones = shownOnes()
        val out = if (shuangpin) {
            resolveShuangpin(action, source, multiTap, time, typing, semicolon, ones)
        } else {
            resolve(action, source, multiTap, time, typing, letters, ones).let { if (table == null) it else tableCoded(it, typing, letters, table) }
        }
        // 1 right after it is the separator, though the engine has not told of the typing yet
        if (isTypingKey(out)) typing = true
        super.onAction(offering(key, if (shuangpin || table != null) out else coded(out, typing, letters), source), source)
    }

    /** As the host is told: `CapabilityFlags`. */
    var fieldCapabilities = 0L

    private fun onEnglish(action: KeyAction, key: Char?, source: KeyActionListener.Source, time: Long) {
        if (action is KeyAction.CapsAction) {
            multiTap.reset()
            shift.pressed(action.lock)
            canvas?.invalidateScene()
            super.onAction(action, source)
            return
        }
        val spells = RustImKeyboards.spellsWords(
            predictive = englishTyping.getValue() == T9EnglishTyping.Predictive,
            suggests = EngineState.englishSuggests.value,
            capabilities = fieldCapabilities,
        )
        val out = resolveEnglish(action, source, multiTap, time, typing, spells, shift.upper, runUpper, letters, shownOnes())
        if (startsLetter(out)) {
            runUpper = shift.typed()
            canvas?.invalidateScene()
            // 1 right after it is an apostrophe, though the engine has not told of the word yet
            if (out !is KeyAction.CommitAction) typing = true
        }
        super.onAction(offering(key, out, source), source)
    }

    override val capsLocked: Boolean get() = shift.caps == AutoCaps.Caps.LOCK

    override fun applyAutoCaps(wants: Boolean) {
        if (english && shift.auto(wants)) canvas?.invalidateScene()
    }

    override fun onAttach() {
        super.onAttach()
        table?.attached()
        if (!english) return
        shift.reset()
        canvas?.invalidateScene()
    }

    override fun onDetach() {
        table?.detached()
        super.onDetach()
    }

    /** Not by this keyboard's commit: 1 next is a symbol of its own, not one replacing a ， before the cursor. */
    fun cursorMoved() = multiTap.reset()

    private class Pressed(val digit: Char, val time: Long)

    private class Previewing(val key: KeyRef, val letters: String, val letter: String)

    private var previewing: Previewing? = null

    private fun previewCase(letter: Char): String = LetterCaseRule.shown(
        letter.toString(),
        if (english) runUpper else LetterCaseRule.upper(letterCase.case, Shift.None, shiftless = true),
    )

    private var pressed: Pressed? = null

    override fun onPopupAction(action: PopupAction) {
        val shown = when (action) {
            is PopupAction.PreviewAction -> {
                val digit = action.key.id.singleOrNull()?.takeIf { it in '1'..'9' }
                val now = SystemClock.uptimeMillis()
                pressed = digit?.let { Pressed(it, now) }
                val letter = digit?.takeUnless { shuangpin }?.let { multiTap.peek(it, letters.letters(it), now) }
                previewing = letter?.let { Previewing(action.key, action.content, previewCase(it)) }
                previewing?.let { action.copy(content = it.letter) }
            }
            is PopupAction.PreviewUpdateAction ->
                previewing?.takeIf { it.key == action.key && it.letters == action.content }?.let { action.copy(content = it.letter) }
            else -> null
        }
        super.onPopupAction(shown ?: action)
    }

    override val keysIm: String get() = imeName

    override val strokesDrawn get() = glide != null

    // not a lazy: the scene may ask during BaseKeyboard's init, before this class's fields are assigned (a
    // lazy's delegate would be null too). The null branch is taken only then
    override val keysNineLetters: Map<Char, String> get() = nineLettersMade ?: nineLetters()

    private val nineLettersMade: Map<Char, String>? = nineLetters()

    private fun nineLetters() = ('2'..'9').associateWith { lettersOn(it, letters, english, shuangpin).lowercase() }

    override fun onInputMethodUpdate(ime: InputMethodEntry) {
        super.onInputMethodUpdate(ime)
        showInputMethodName(ime)
        table?.typed(ime.uniqueName)
    }

    override fun sceneEnv(look: ThemeLook, layout: SceneLayout, width: Int, height: Int): Env {
        val state = TextBoardState(semicolonScheme = shuangpin && semicolon, langKey = showLangSwitchKey.getValue(), holdVoice = holdsToTalk).let { table?.state(it) ?: it }
        val base = state.input()
        val input = base.copy(ime = if (english) "english" else base.ime, composing = columnState.composing)
        val texts = Texts(
            alts = keyReadings(layout),
            other = table?.names().orEmpty() + schemeTexts.toDraw(keysIm),
            imeName = shownImeName.orEmpty(),
            letterCase = LetterCaseRule.forIme(letterCase.case, english),
            nineLetters = ('2'..'9').associate { d -> d.toString() to lettersOn(d, letters, english, shuangpin).let { if (english && shift.upper) it.uppercase() else it } },
            a11yGrouped = context.getString(R.string.a11y_key_grouped),
            a11ySpace = context.getString(R.string.a11y_key_space_with_ime),
            punctuation = keysPunctuation,
        ).withReturn()
        val caps = when {
            !english -> Shift.None
            else -> when (shift.caps) {
                AutoCaps.Caps.NONE -> Shift.None
                AutoCaps.Caps.ONCE -> Shift.Once
                AutoCaps.Caps.LOCK -> Shift.Lock
            }
        }
        return SceneEnvs.of(this, look, theme.isDark, width, height, input = input, split = splitInPlace(layout), shift = caps, texts = texts, marks = keyMarks(layout).also { nineOne = it.nineOne })
    }

    // last: the scene reads the state above
    init {
        drawKeysWithScene(custom?.let { customLayout(context, it) } ?: SceneLayouts.of(context, LAYOUT))
    }
}
