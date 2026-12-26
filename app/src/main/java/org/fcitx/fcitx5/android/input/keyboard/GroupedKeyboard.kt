/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.annotation.SuppressLint
import android.content.Context
import androidx.annotation.VisibleForTesting
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.core.UNICODE
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.rs.RustLetterBoard
import org.fcitx.fcitx5.android.engine.rs.RustSceneGroups
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.runtime.TableBoard
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneEnvs
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneLayout
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneLayouts
import org.fcitx.fcitx5.android.input.popup.PopupAction
import org.fcitx.fcitx5.android.input.scene.KeyRef
import org.fcitx.fcitx5.android.input.scene.SceneGroups
import org.fcitx.fcitx5.android.input.scene.TextBoardState
import org.fcitx.fcitx5.android.input.theme.KeyNames
import org.fcitx.fcitx5.android.scene.KeyNode
import org.fcitx.fcitx5.android.scene.Scene
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.LetterCaseRule
import org.fcitx.fcitx5.android.scene.engine.Shift
import org.fcitx.fcitx5.android.scene.engine.Texts
import org.fcitx.fcitx5.android.scene.look.ThemeLook
import timber.log.Timber

/**
 * A tap sends its group's code (private use), read by the engine as any of its letters, with where across
 * the key it fell so that side's letter weighs more (讯飞's 你好 for nihao). A layout's own groups (a theme's
 * 17 keys) go on codes of their own, 双拼's apart from pinyin's; any other grouping is logged and the built-in layout drawn.
 */
@SuppressLint("ViewConstructor")
class GroupedKeyboard private constructor(
    context: Context,
    theme: Theme,
    private val kind: ImKeyboards.Layout,
    // named apart from the properties below, which an initializer would otherwise not see
    private val builtInSemicolon: Boolean,
    private val grouping: Grouping,
) : BaseKeyboard(context, theme, themeBoard = layoutOf(gridOf(kind))), TypingKeys {

    /** [semicolon]: 双拼's scheme types `;` on the 18 keys. */
    constructor(context: Context, theme: Theme, kind: ImKeyboards.Layout = ImKeyboards.Layout.PINYIN14, semicolon: Boolean = false, custom: String? = null) :
        this(context, theme, kind, semicolon, grouping(context, gridOf(kind), typistOf(kind, semicolon), custom = custom))

    // not the app's own of its id, drawn where the engine refused the pack's (SceneBoard.ownLayout): those
    // keys are the built-in groups'
    private fun ownOn(layout: SceneLayout?): Boolean = grouping.own != null && layout === grouping.layout

    private val ownDrawn: Boolean get() = ownOn(drawnLayout)

    private fun semicolonOn(layout: SceneLayout?): Boolean = builtInSemicolon || ownOn(layout)

    companion object {
        const val Name14 = "Grouped14"

        const val Name18 = "Grouped18"

        const val Name18Plain = "Grouped18Plain"

        const val NamePinyin18 = "GroupedPinyin18"

        const val NameShuangpin14 = "GroupedShuangpin14"

        const val NameTable14 = "GroupedTable14"

        const val NameTable18 = "GroupedTable18"

        internal class Grouping(val letters: NineKeyLetters, val own: List<String>?, val layout: SceneLayout?)

        internal fun grouping(context: Context, builtIn: NineKeyLetters, typist: SceneGroups.Typist, log: Boolean = true, custom: String? = null): Grouping {
            val id = layoutOf(builtIn)
            val shown = custom?.let { customLayout(context, it) } ?: SceneLayouts.of(context, id) ?: return Grouping(builtIn, null, null)
            val groups = RustSceneGroups(shown.layout, shown.fragments)
            return when (val taken = groups.taken(builtIn, typist)) {
                SceneGroups.Taken.BuiltIn -> Grouping(NineKeyLetters.custom(groups.written), null, shown)
                is SceneGroups.Taken.Own -> Grouping(taken.letters, taken.written, shown)
                is SceneGroups.Taken.Refused -> {
                    // a settings page asks on each refresh ([KeyboardLabels]): only the keyboard made logs it
                    if (log) Timber.e("scene layout %s: %s", id, taken.why)
                    Grouping(builtIn, null, SceneLayouts.builtIn(context, id))
                }
            }
        }

        private fun gridOf(kind: ImKeyboards.Layout): NineKeyLetters = when (kind) {
            ImKeyboards.Layout.PINYIN14, ImKeyboards.Layout.SHUANGPIN14, ImKeyboards.Layout.TABLE14 -> NineKeyLetters.G14
            else -> NineKeyLetters.G18
        }

        private fun typistOf(kind: ImKeyboards.Layout, semicolon: Boolean) = when (kind) {
            ImKeyboards.Layout.TABLE14, ImKeyboards.Layout.TABLE18 -> SceneGroups.Typist.TABLE
            ImKeyboards.Layout.SHUANGPIN14, ImKeyboards.Layout.SHUANGPIN18 -> if (semicolon) SceneGroups.Typist.SHUANGPIN_SEMICOLON else SceneGroups.Typist.SHUANGPIN
            else -> SceneGroups.Typist.PINYIN
        }

        internal fun layoutOf(letters: NineKeyLetters): String = when (letters) {
            NineKeyLetters.G14 -> KeyNames.K14
            NineKeyLetters.G18 -> KeyNames.K18
            else -> error("no grouped keyboard of ${letters.tag()}")
        }

        private fun groupsOf(letters: NineKeyLetters, semicolon: Boolean) =
            letters.tag().split(',').map { if (semicolon) it else it.replace(";", "") }

        private const val LOOK_UP = "code:U+F0104"
    }

    override fun onAddressChanged() {
        canvas?.invalidateScene()
    }

    private fun groupPlaces(): List<Pair<Char, ScenePlace>> =
        canvas?.shownKeys.orEmpty().mapNotNull { k -> k.letters?.let { it.group[0] to scenePlace(k.id, k.copy == 1) } }

    override val glide = glideInput(
        letters = { groupPlaces() },
        enabled = { false },
    ) { _, _ -> }

    override val strokesDrawn get() = true

    // what the drawn layout's keys send: the app's own where the engine refused another's
    @get:VisibleForTesting
    internal val board: RustLetterBoard get() {
        val layout = drawnLayout ?: grouping.layout
        boardKept?.takeIf { it.first === layout }?.let { return it.second }
        return RustLetterBoard(kind, builtInSemicolon, groups = layout?.let { RustSceneGroups(it.layout, it.fragments) }).also { boardKept = layout to it }
    }

    private var boardKept: Pair<SceneLayout?, RustLetterBoard>? = null

    override fun typingKeys(): List<TypingKey> = board.typingKeys(canvas?.shownKeys.orEmpty())

    override val sceneTable = object : SceneKeyDef.Table {
        override fun group(letters: String, node: KeyNode): KeyAction? = board.press(node)?.action()
    }

    // ， and 。 in Chinese, as keysPunctuation has them (the address keys commit as they are, and say so)
    private fun mapped(p: String) = keysPunctuation.getOrDefault(p, p)

    public override fun onPopupAction(action: PopupAction) {
        val shown = when (action) {
            is PopupAction.PreviewAction -> action.copy(content = previewOf(cased(action.content), action.key, { it }, ::mapped))
            is PopupAction.PreviewUpdateAction -> if (action.shown) action
            else action.copy(content = previewOf(if (action.words) action.content else cased(action.content), action.key, { it }, ::mapped))
            else -> action
        }
        super.onPopupAction(shown)
    }

    private val table: TableOnKeys? = if (kind != ImKeyboards.Layout.TABLE14 && kind != ImKeyboards.Layout.TABLE18) null else TableOnKeys(
        board = { if (ownDrawn) TableBoard.OWN else if (kind == ImKeyboards.Layout.TABLE14) TableBoard.KEYS14 else TableBoard.KEYS18 },
        changed = { canvas?.invalidateScene() },
    )

    override fun onAction(action: KeyAction, source: KeyActionListener.Source) {
        table?.let { board.tableKeys = it.keys }
        val key = (action as? KeyAction.HostKeyAction)?.act?.singleOrNull()
        val sent = when {
            key != null -> if (source == KeyActionListener.Source.Popup) board.picked(key) else board.press(key.toString())
            table != null && (action as? KeyAction.SymAction)?.sym?.sym == UNICODE + Keyboard.LOOKUP -> board.press(LOOK_UP)
            else -> null
        }
        super.onAction(sent?.action() ?: action, source)
    }

    override fun pressed(key: KeyRef, clickAt: Float, clickDown: Float, action: KeyAction): KeyAction {
        val touch = (action as? KeyAction.SymAction)?.touch
        // one of a send= is no group's
        val node = canvas?.keyAt(key.id, if (key.copy) 1 else 0)?.takeIf { it.letters != null && "send" !in it.actions } ?: return action
        return board.press(node, clickAt, clickDown)?.action(touch) ?: action
    }

    override val keysIm: String get() = imeName

    private val letterCase by AppPrefs.getInstance().keyboard.letterCase
    private val upper: Boolean get() = LetterCaseRule.upper(letterCase.case, Shift.None, shiftless = true)

    private fun cased(content: String) =
        if (content.isNotEmpty() && content.all { it.isLetter() || it == ';' }) LetterCaseRule.shown(content, upper) else content

    override fun onInputMethodUpdate(ime: InputMethodEntry) {
        super.onInputMethodUpdate(ime)
        showInputMethodName(ime)
        table?.typed(ime.uniqueName)
    }

    override fun sceneEnv(look: ThemeLook, layout: SceneLayout, width: Int, height: Int): Env {
        val state = TextBoardState(
            semicolonScheme = groupsOf(if (ownOn(layout)) grouping.letters else gridOf(kind), semicolonOn(layout)).any { ';' in it },
            // read of a table alone: 拼 is 分词 while a code is typed
            composing = returnAppearance.composing,
            address = address,
            langKey = showLangSwitchKey.getValue(),
            holdVoice = holdsToTalk,
        ).let { table?.state(it) ?: it }
        val texts = Texts(
            alts = keyReadings(layout),
            other = table?.names().orEmpty() + schemeTexts.toDraw(keysIm),
            imeName = shownImeName.orEmpty(),
            letterCase = letterCase.case,
            comma = mapped(","),
            period = mapped("."),
            confirm = context.getString(R.string.key_confirm),
            punctuation = keysPunctuation,
            // the formats as they are: the engine fills their places (getString with no arguments formats nothing)
            a11yGrouped = context.getString(R.string.a11y_key_grouped),
            a11ySpace = context.getString(R.string.a11y_key_space_with_ime),
        ).withReturn()
        return SceneEnvs.of(this, look, theme.isDark, width, height, input = state.input(), split = splitInPlace(layout), texts = texts, marks = keyMarks(layout))
    }

    // told before any key is tapped, and again by a keyboard kept while another's own groups were shown. Not as
    // made: a preview never shown would change the groups. Nor where the engine refused the layout
    override fun onAttach() {
        super.onAttach()
        attached = true
        tellOwnKeys()
        table?.attached()
    }

    private var attached = false

    override fun onDetach() {
        attached = false
        table?.detached()
        super.onDetach()
    }

    private fun tellOwnKeys() {
        val own = grouping.own ?: return
        if (ownDrawn) EngineState.ownKeys = own else if (EngineState.ownKeys === own) EngineState.ownKeys = null
    }

    override fun onSceneBuilt(scene: Scene?) {
        super.onSceneBuilt(scene)
        if (!attached) return
        tellOwnKeys()
        table?.tell()
    }

    // last: the scene reads the state above
    init {
        drawKeysWithScene(grouping.layout)
    }
}
