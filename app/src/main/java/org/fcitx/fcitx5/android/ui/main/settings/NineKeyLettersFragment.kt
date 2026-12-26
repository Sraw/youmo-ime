/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.os.Bundle
import android.text.InputFilter
import android.text.InputType
import android.view.View
import android.widget.EditText
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import com.google.android.material.R as MaterialR
import com.google.android.material.button.MaterialButton
import kotlin.coroutines.CoroutineContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.daemon.HostConnection
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.punctuation.PunctuationStartKeys
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.rs.RustLetterBoard
import org.fcitx.fcitx5.android.scene.engine.LetterCaseRule
import org.fcitx.fcitx5.android.scene.engine.Shift
import org.fcitx.fcitx5.android.ui.common.HoldsTyped
import org.fcitx.fcitx5.android.ui.common.PageDialogs
import org.fcitx.fcitx5.android.ui.main.settings.search.PageEntry
import org.fcitx.fcitx5.android.ui.main.settings.search.SearchablePage
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp
import splitties.views.dsl.core.add
import splitties.views.dsl.core.horizontalLayout
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.verticalLayout

/** 九键's letters per digit key, drawn as the keyboard has them, those differing from a phone's outlined. */
class NineKeyLettersFragment : KeyCapsPageFragment(), HoldsTyped {

    private val pref get() = AppPrefs.getInstance().keyboard.t9Letters

    private val dialogs = PageDialogs(this)

    override val typed get() = dialogs.typed

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        dialogs.restore(savedInstanceState)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        dialogs.save(outState)
    }

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        super.onViewCreated(view, savedInstanceState)
        dialogs.askAgain { of -> of?.let { edit(it.single()) } }
    }

    override fun onDestroyView() {
        dialogs.dismiss()
        super.onDestroyView()
    }

    private val letters: NineKeyLetters get() = NineKeyLetters.parse(pref.getValue())

    /** And has the engine read it. */
    private fun save(value: NineKeyLetters) =
        saveLetters(value, letters, { pref.setValue(it.serialize()) }, HostDaemon.getFirstConnectionOrNull())

    override fun rebuild() {
        val ctx = requireContext()
        val current = letters
        content.apply {
            removeAllViews()
            add(text(ctx, getString(R.string.t9_letters_hint), body = true), lParams(matchParent))
            Rows.forEachIndexed { i, row ->
                add(ctx.horizontalLayout {
                    row.forEach { add(key(ctx, it, current), lParams(0, ctx.dp(KeyHeight)) {
                        weight = 1f
                        marginStart = ctx.dp(3)
                        marginEnd = ctx.dp(3)
                    }) }
                }, lParams(matchParent) { topMargin = ctx.dp(if (i == 0) 16 else 6) })
            }
            val missing = current.missing
            if (missing.isNotEmpty()) {
                add(text(ctx, getString(R.string.t9_letters_missing, missing.uppercase().toList().joinToString(" ")), body = true).apply {
                    setTextColor(ctx.styledColor(androidx.appcompat.R.attr.colorError))
                }, lParams(matchParent) { topMargin = ctx.dp(16) })
            }
            if (!current.isStandard) {
                add(MaterialButton(ctx, null, MaterialR.attr.materialButtonOutlinedStyle).apply {
                    setText(R.string.reset_all)
                    setOnClickListener { confirmResetAll() }
                }, lParams { topMargin = ctx.dp(12) })
            }
        }
    }

    // as 九键 shows them (中文键盘字母大小写)
    private val upper: Boolean
        get() = LetterCaseRule.upper(AppPrefs.getInstance().keyboard.letterCase.getValue().case, Shift.None, shiftless = true)

    private fun one(ctx: Context): String {
        val marks = PunctuationStartKeys.known.orEmpty()
        val nineOne = KeyCaps.nineOne(ctx, marks)
        return RustLetterBoard.ones(nineOne.joinToString(""), nineOne, marks).joinToString("")
    }

    private fun key(ctx: Context, digit: Char, current: NineKeyLetters): View {
        // 1 types punctuation: drawn as on the keyboard, not set here
        if (digit == '1') return KeyCaps.key(ctx, one(ctx), "1", marked = false, dimmed = true).apply { isClickable = false }
        val shown = current.letters(digit)
        val edited = shown != NineKeyLetters.STANDARD.letters(digit)
        val state = getString(R.string.edited_x, digit.toString()).takeIf { edited }
        return KeyCaps.key(ctx, LetterCaseRule.shown(shown, upper), digit.toString(), marked = edited, dimmed = shown.isEmpty(), state = state).apply {
            setOnClickListener { edit(digit) }
        }
    }

    private fun edit(digit: Char) {
        val ctx = requireContext()
        val current = letters
        val default = NineKeyLetters.STANDARD.letters(digit)
        val field = EditText(ctx).apply {
            setText(current.letters(digit))
            hint = getString(R.string.t9_letters_field_hint, default)
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
            filters = arrayOf(InputFilter { source, start, end, _, _, _ ->
                // letters alone; how many is NineKeyLetters' to cut
                val kept = source.subSequence(start, end).filter { it.lowercaseChar() in 'a'..'z' }.toString().lowercase()
                if (kept == source.subSequence(start, end).toString()) null else kept
            }, InputFilter.LengthFilter(NineKeyLetters.MAX))
            isSingleLine = true
        }
        val box = ctx.verticalLayout {
            val pad = ctx.dp(24)
            setPadding(pad, ctx.dp(8), pad, 0)
            add(text(ctx, getString(R.string.t9_letters_editor_hint), body = false), lParams(matchParent))
            add(field, lParams(matchParent) { topMargin = ctx.dp(8) })
        }
        val builder = AlertDialog.Builder(ctx)
            .setTitle(getString(R.string.t9_letters_of, digit.toString()))
            .setView(box)
            .setPositiveButton(android.R.string.ok) { _, _ ->
                save(current.withEdit(digit, field.text.toString()))
                rebuild()
            }
            .setNegativeButton(android.R.string.cancel, null)
        if (current.letters(digit) != default) {
            builder.setNeutralButton(R.string.reset_this_key) { _, _ ->
                save(current.withEdit(digit, default))
                rebuild()
            }
        }
        dialogs.own(builder.show(), of = digit.toString())
        // after the dialog focused it, which put the cursor at the start
        field.post { field.setSelection(field.text.length) }
    }

    private fun confirmResetAll() {
        val dialog = AlertDialog.Builder(requireContext())
            .setTitle(R.string.reset_all)
            .setMessage(R.string.t9_letters_reset_all_message)
            .setPositiveButton(android.R.string.ok) { _, _ ->
                save(NineKeyLetters.STANDARD)
                rebuild()
            }
            .setNegativeButton(android.R.string.cancel, null)
            .show()
        dialogs.own(dialog)
    }

    private fun text(ctx: Context, s: String, body: Boolean) = TextView(ctx).apply {
        text = s
        textSize = if (body) 14f else 12f
        setTextColor(ctx.styledColor(MaterialR.attr.colorOnSurfaceVariant))
    }

    // the keys are found as the page; 全部恢复默认 exists only once a key changed
    companion object : SearchablePage {
        private val Rows = listOf("123", "456", "789")
        private const val KeyHeight = 60

        override fun searchEntries(context: Context) = emptyList<PageEntry>()
    }
}

/** Typed with no letter, [digit] is as on a phone (the field's hint), not a key typing nothing. */
internal fun NineKeyLetters.withEdit(digit: Char, typed: String): NineKeyLetters {
    val kept = NineKeyLetters.normalize(typed).ifEmpty { NineKeyLetters.STANDARD.letters(digit) }
    return NineKeyLetters.of(('2'..'9').map { if (it == digit) kept else letters(it) })
}

/** The engine reads them once fcitx is ready; without [fcitx] it reads them as it starts. */
internal fun saveLetters(
    value: NineKeyLetters,
    kept: NineKeyLetters,
    keep: (NineKeyLetters) -> Unit,
    fcitx: HostConnection?,
    context: CoroutineContext = Dispatchers.Main.immediate,
) {
    // unchanged: the reload (which rereads the user's words too) is for nothing
    if (value == kept) return
    keep(value)
    if (fcitx == null) return
    // the app's data, not fcitx's config: reread on reload. Once ready: a starting fcitx may have read the old ones, and
    // runIfReady would drop the reload
    fcitx.lifecycleScope.launch(context) { fcitx.runOnReady { reloadEngine() } }
}
