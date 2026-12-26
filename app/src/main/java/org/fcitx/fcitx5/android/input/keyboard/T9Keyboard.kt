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
import org.fcitx.fcitx5.android.engine.rs.RustLetterBoard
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

        private const val LOOK_UP = "code:U+F0104"

        private fun T9State.offersSyllables() = composing && syllables.isNotEmpty()

        // the list's id: a pick shown before a key replaced the list is dropped
        private fun syllable(state: T9State, i: Int) = KeyAction.SymAction(KeySym(UNICODE + Keyboard.syllableKey(i, state.id).code), KeyStates.Virtual)

        internal fun lettersOn(d: Char, letters: NineKeyLetters, english: Boolean, shuangpin: Boolean) = when {
            shuangpin -> NineKeyLetters.NINE_SP.letters(NineKeyLetters.NINE_SP.codes[d - '2']).uppercase()
            english -> letters.letters(d).lowercase()
            else -> letters.letters(d).uppercase()
        }

        internal fun startsLetter(action: KeyAction): Boolean = when (action) {
            is KeyAction.SymAction -> action.sym.sym - UNICODE in Keyboard.NINE_DIGITS || action.sym.sym - UNICODE in Keyboard.NINE_LETTERS
            is KeyAction.HostKeyAction -> action.act.singleOrNull()?.isLetter() == true
            is KeyAction.CommitAction -> action.replacing.isEmpty() && action.text.singleOrNull()?.isLetter() == true
            else -> false
        }
    }

    override fun scrollInput() = Input(ime = if (english) "english" else "pinyin", composing = !english && columnState.offersSyllables())

    override fun sideInput() = scrollInput()

    override val columnEnglish: Boolean get() = english

    override fun columnSyllables(): List<String> = columnState.syllables

    override fun columnSaid(): List<String> = columnState.said

    override fun pickSyllable(i: Int): KeyAction = syllable(columnState, i)

    override fun typingKeys(): List<TypingKey> = board.typingKeys(canvas?.shownKeys.orEmpty())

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
            board.reset()
            onAction(KeyAction.GlideAction(Glide(path, layout)))
        }
    }

    private val letterCase by AppPrefs.getInstance().keyboard.letterCase

    private val multiTapPref = AppPrefs.getInstance().keyboard.t9MultiTap

    private val kind = when {
        forTable -> ImKeyboards.Layout.TABLE_NINE
        english -> ImKeyboards.Layout.ENGLISH_NINE
        shuangpin -> ImKeyboards.Layout.SHUANGPIN_NINE
        else -> ImKeyboards.Layout.PINYIN_NINE
    }

    private fun boardOf(setting: T9MultiTap) = RustLetterBoard(kind, semicolon, setting.timeout).letters(letters)

    private var board = boardOf(multiTapPref.getValue())

    @Keep
    private val multiTapListener = ManagedPreference.OnChangeListener<T9MultiTap> { _, v ->
        board = boardOf(v)
    }

    private val englishTyping = AppPrefs.getInstance().keyboard.t9EnglishTyping

    private val shift = RustNineKeyShift()

    private var columnState = T9State()

    private var typing = false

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
        if (!state.composing && was) board.reset()
        columnState = state
        typing = state.composing
        columns.update()
        if (state.composing != was) canvas?.invalidateScene()
    }

    // the marks of the last scene's env, so as the finger saw the key
    private var nineOne: List<String> = emptyList()

    // [key] as pressed or picked; null: not a key of these, sent as it is
    private fun sent(key: Char, source: KeyActionListener.Source, time: Long, touch: Touch?, spells: Boolean = false): KeyAction? {
        if (source == KeyActionListener.Source.Popup) return board.picked(key, spells)?.action()
        val one = key == '1'
        val now = RustLetterBoard.Now(
            time, typing, if (one) keysPunctuation else emptyMap(), if (one) nineOne else emptyList(), upper = english && shift.upper, spells = spells,
        )
        val label = if (one) canvas?.shownKeys?.firstOrNull { it.actions["send"] == "1" }?.label.orEmpty() else ""
        val (across, down) = touch?.run { dx + 0.5f to dy + 0.5f } ?: (Float.NaN to Float.NaN)
        val told = board.press(key.toString(), label, across, down, now)
        // a letter pressed again is that one, wherever it fell
        val again = (told as? RustLetterBoard.Sent.Key)?.code?.let { it in Keyboard.LETTERS } == true
        val sent = told?.action(touch.takeIf { key in '2'..'9' && !again })
        return if (one && sent is KeyAction.CommitAction) sent.copy(punctuation = true, marks = keysPunctuation) else sent
    }

    override fun keyState() = super.keyState().copy(
        besideOne = BesideOne(AppPrefs.getInstance().internal.scrollLists.getValue(), english, ScrollColumn.fieldOf(address)),
    )

    // 1 shows what the column lacks
    override fun onAddressChanged() {
        canvas?.invalidateScene()
    }

    override fun onAction(action: KeyAction, source: KeyActionListener.Source) {
        val key = (action as? KeyAction.HostKeyAction)?.act?.singleOrNull()
        val time = pressed?.takeIf { it.digit == key }?.time ?: SystemClock.uptimeMillis()
        pressed = null
        if (english) return onEnglish(action, key, source, time)
        table?.let { board.tableKeys = it.keys }
        val touch = (action as? KeyAction.HostKeyAction)?.touch
        val out = when {
            key != null -> sent(key, source, time, touch)
            table != null && (action as? KeyAction.SymAction)?.sym?.sym == UNICODE + Keyboard.LOOKUP -> board.press(LOOK_UP)?.action()
            else -> null.also { board.reset() }
        }
        // 1 right after it is the separator, though the engine has not told of the typing yet
        if (source != KeyActionListener.Source.Popup && key in '2'..'9' && out is KeyAction.SymAction) typing = true
        super.onAction(out.unlessItself(key, action), source)
    }

    // a digit sent as itself keeps what it was pressed with
    private fun KeyAction?.unlessItself(key: Char?, action: KeyAction) =
        if (this == null || key != null && (this as? KeyAction.HostKeyAction)?.act == key.toString()) action else this

    /** As the host is told: `CapabilityFlags`. */
    var fieldCapabilities = 0L

    private fun onEnglish(action: KeyAction, key: Char?, source: KeyActionListener.Source, time: Long) {
        if (action is KeyAction.CapsAction) {
            board.reset()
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
        if (key == null) board.reset()
        val out = key?.let { sent(it, source, time, (action as KeyAction.HostKeyAction).touch, spells) }.unlessItself(key, action)
        if (startsLetter(out)) {
            shift.typed()
            canvas?.invalidateScene()
            // 1 right after it is an apostrophe, though the engine has not told of the word yet
            if (out !is KeyAction.CommitAction) typing = true
        }
        super.onAction(out, source)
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
    fun cursorMoved() = board.reset()

    private class Pressed(val digit: Char, val time: Long)

    private class Previewing(val key: KeyRef, val letters: String, val letter: String)

    private var previewing: Previewing? = null

    // English's as the run is typed
    private fun previewCase(letter: String): String =
        if (english) letter else LetterCaseRule.shown(letter, LetterCaseRule.upper(letterCase.case, Shift.None, shiftless = true))

    private var pressed: Pressed? = null

    override fun onPopupAction(action: PopupAction) {
        val shown = when (action) {
            is PopupAction.PreviewAction -> {
                val digit = action.key.id.singleOrNull()?.takeIf { it in '1'..'9' }
                val now = SystemClock.uptimeMillis()
                pressed = digit?.let { Pressed(it, now) }
                val letter = digit?.let { board.peek(it, now) }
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
