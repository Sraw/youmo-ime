/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.annotation.SuppressLint
import android.content.Context
import androidx.annotation.VisibleForTesting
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
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.stroke.StrokeKeys
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneEnvs
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneLayout
import org.fcitx.fcitx5.android.input.keys.KeyListsCache
import org.fcitx.fcitx5.android.input.scene.TextBoardState
import org.fcitx.fcitx5.android.input.theme.KeyNames
import org.fcitx.fcitx5.android.scene.KeyNode
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.Texts
import org.fcitx.fcitx5.android.scene.look.ThemeLook

/**
 * 笔画's keyboard: the five strokes, ＊ and 、 (通配 and 分词 while typing), 重输, on the nine keys' frame. Its keys send
 * the layout's `action:stroke-…` placeholders as [Keyboard.STROKE_KEYS] codes, which only 笔画's session reads; held
 * and swiped they are the nine keys of their place (stroke/1 … stroke/9), with settings of their own.
 */
@SuppressLint("ViewConstructor")
class StrokeKeyboard(
    context: Context,
    theme: Theme,
) : BaseKeyboard(context, theme, themeBoard = KeyNames.STROKE) {

    companion object {
        const val Name = "Stroke"

        private const val PREFIX = "stroke-"

        // what the layout's `when="ime=…"` calls it
        private const val SCENE_IME = "stroke"

        private val WRITTEN = (1..9).mapTo(HashSet()) { "stroke/$it" }

        // in StrokeKeys.CHARS' order
        private val NAMES = listOf("h", "s", "p", "n", "z", "any", "split", "clear")

        /** `stroke-h` … `stroke-z`, `stroke-any`, `stroke-split`, `stroke-clear`, `stroke-zero`; null else (the key does nothing, logged). */
        internal fun placeholder(name: String): KeyAction? {
            if (name == PREFIX + "zero") return KeyAction.SymAction(KeySym(UNICODE + Keyboard.STROKE_ZERO), KeyStates.Virtual)
            val i = NAMES.indexOf(name.removePrefix(PREFIX)).takeIf { name.startsWith(PREFIX) && it >= 0 } ?: return null
            return KeyAction.SymAction(KeySym(UNICODE + Keyboard.strokeInputKey(StrokeKeys.CHARS[i])), KeyStates.Virtual)
        }

        private val SAID = mapOf(
            "a11y_key_stroke_h" to R.string.a11y_key_stroke_h,
            "a11y_key_stroke_s" to R.string.a11y_key_stroke_s,
            "a11y_key_stroke_p" to R.string.a11y_key_stroke_p,
            "a11y_key_stroke_n" to R.string.a11y_key_stroke_n,
            "a11y_key_stroke_z" to R.string.a11y_key_stroke_z,
            "a11y_key_stroke_any" to R.string.a11y_key_stroke_any,
            "a11y_key_stroke_star" to R.string.a11y_key_stroke_star,
            "a11y_key_stroke_split" to R.string.a11y_key_stroke_split,
            "a11y_key_stroke_comma" to R.string.a11y_key_stroke_comma,
            "a11y_key_stroke_clear" to R.string.a11y_key_stroke_clear,
        )
    }

    override fun onAddressChanged() {
        canvas?.invalidateScene()
    }

    private var typing = false

    private var scope: CoroutineScope? = null

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        scope = CoroutineScope(Dispatchers.Main.immediate + Job()).also { s ->
            s.launch {
                EngineState.syllables.map { it.im == InputMethodCatalog.STROKE && it.composing && !it.inking }.collectLatest(::showTyping)
            }
        }
    }

    override fun onDetachedFromWindow() {
        scope?.cancel()
        scope = null
        super.onDetachedFromWindow()
    }

    @VisibleForTesting
    internal fun showTyping(now: Boolean) {
        if (now == typing) return
        typing = now
        canvas?.invalidateScene()
    }

    override val keysIm: String get() = imeName

    // its 3×3's defaults are the nine keys' of the same place, by the user's 按键字母; not a lazy, as T9Keyboard's:
    // the scene may ask during BaseKeyboard's init, before this class's fields are assigned
    override val keysNineLetters: Map<Char, String> get() = nineLettersMade ?: nineLetters()

    private val nineLettersMade: Map<Char, String>? = nineLetters()

    private fun nineLetters() = KeyListsCache.nineLettersOf(AppPrefs.getInstance().keyboard.t9Letters.getValue())

    // a long press's or swipe's letter or digit as it is: sent as a key, h s p n z would be strokes
    override fun onAction(action: KeyAction, source: KeyActionListener.Source) = super.onAction(asItIs(action, source), source)

    private fun asItIs(action: KeyAction, source: KeyActionListener.Source): KeyAction {
        val c = (action as? KeyAction.HostKeyAction)?.act?.singleOrNull()?.takeIf { source == KeyActionListener.Source.Popup }
        return if (c != null && c.code < 128 && c.isLetterOrDigit()) KeyAction.CommitAction(c.toString()) else action
    }

    // 手写 alone, on the 3×3 the nine keys are written on; no places while it is off, or the guard of swipes while typing
    // and the two-finger swipes, which go by them, would take these keys for letters
    override val glide = glideInput(
        letters = { if (writes) canvas?.shownKeys.orEmpty().filter { it.shortcut in WRITTEN }.map { ' ' to scenePlace(it.id, it.copy == 1) } else emptyList() },
        enabled = { false },
    ) { _, _ -> }

    override fun onInputMethodUpdate(ime: InputMethodEntry) {
        super.onInputMethodUpdate(ime)
        showInputMethodName(ime)
    }

    override val sceneTable = object : SceneKeyDef.Table {
        override fun action(name: String, node: KeyNode): KeyAction? = placeholder(name)
    }

    override fun sceneString(name: String): String? = SAID[name]?.let(context::getString) ?: super.sceneString(name)

    override fun sceneEnv(look: ThemeLook, layout: SceneLayout, width: Int, height: Int): Env {
        val state = TextBoardState(address = address, langKey = showLangSwitchKey.getValue(), holdVoice = holdsToTalk)
        // not pinyin's: the side column shows no syllables
        val input = state.input().copy(ime = SCENE_IME, composing = typing)
        val texts = Texts(
            alts = keyReadings(layout),
            imeName = shownImeName.orEmpty(),
            comma = keysPunctuation.getOrDefault(",", ","),
            period = keysPunctuation.getOrDefault(".", "."),
            confirm = context.getString(R.string.key_confirm),
            punctuation = keysPunctuation,
            a11ySpace = context.getString(R.string.a11y_key_space_with_ime),
        ).withReturn()
        return SceneEnvs.of(this, look, theme.isDark, width, height, input = input, split = splitInPlace(layout), texts = texts, marks = keyMarks(layout))
    }

    // last: the scene reads the state above
    init {
        drawKeysWithScene(KeyNames.STROKE)
    }
}
