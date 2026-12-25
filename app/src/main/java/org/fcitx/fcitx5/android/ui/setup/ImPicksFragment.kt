/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.setup

import android.os.Bundle
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.CompoundButton
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.RadioButton
import android.widget.RadioGroup
import android.widget.ScrollView
import android.widget.TextView
import androidx.annotation.StringRes
import androidx.core.view.ViewCompat
import androidx.core.view.isVisible
import androidx.fragment.app.Fragment
import androidx.fragment.app.activityViewModels
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import com.google.android.material.button.MaterialButton
import com.google.android.material.checkbox.MaterialCheckBox
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.InputMethodNames
import org.fcitx.fcitx5.android.core.ShuangpinNames
import org.fcitx.fcitx5.android.data.prefs.PinyinKeyboard
import org.fcitx.fcitx5.android.databinding.GuideHeadingBinding
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.rs.RustImKeyboards
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.guide.ImPicks
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp

/** The guide's 选中文输入法: read from what the user has, written by 下一步 (SetupActivity) only where something changed. */
class ImPicksFragment : Fragment() {

    private val model: GuideModel by activityViewModels()

    private lateinit var reading: View
    private lateinit var unread: View
    private lateinit var rowsBox: LinearLayout
    private lateinit var failure: TextView
    private lateinit var none: TextView

    private class Row(val im: String, val box: MaterialCheckBox, val number: TextView, val options: View?)

    private val rows = mutableListOf<Row>()
    private var keyboards: RadioGroup? = null
    private val keyboardButtons = mutableMapOf<ImKeyboard, RadioButton>()
    private var schemes: RadioGroup? = null
    private val schemeButtons = mutableMapOf<String, RadioButton>()
    private var luan17Note: TextView? = null

    // set while the views are brought to the picks: their listeners then are not the user's
    private var rendering = false

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, savedInstanceState: Bundle?): View {
        val ctx = requireContext()
        val column = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(ctx.dp(24), ctx.dp(24), ctx.dp(24), ctx.dp(24))
        }
        column.addView(GuideHeadingBinding.inflate(inflater).apply { titleText.setText(R.string.guide_ims_title) }.root)
        column.addView(text(R.string.guide_ims_hint))
        failure = text(0).apply {
            setTextColor(styledColor(androidx.appcompat.R.attr.colorError))
            isVisible = false
        }
        column.addView(failure)
        reading = ProgressBar(ctx).apply { isIndeterminate = true }
        column.addView(reading, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { gravity = Gravity.CENTER })
        unread = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            addView(text(R.string.guide_ims_unread))
            addView(MaterialButton(ctx).apply {
                setText(R.string.guide_retry)
                minHeight = ctx.dp(48)
                setOnClickListener { model.read() }
            })
            isVisible = false
        }
        column.addView(unread)
        rowsBox = LinearLayout(ctx).apply { orientation = LinearLayout.VERTICAL }
        column.addView(rowsBox)
        none = text(R.string.guide_ims_none).apply { isVisible = false }
        column.addView(none)
        column.addView(text(R.string.guide_ims_english, 14f))
        return ScrollView(ctx).apply { addView(column) }
    }

    private fun text(@StringRes res: Int, size: Float = 16f) = requireContext().guideText(res, size)

    override fun onResume() {
        super.onResume()
        model.read()
    }

    override fun onViewCreated(view: View, savedInstanceState: Bundle?) {
        viewLifecycleOwner.lifecycleScope.launch {
            viewLifecycleOwner.repeatOnLifecycle(Lifecycle.State.STARTED) {
                combine(model.read, model.picks, model.failure) { read, picks, failed -> Triple(read, picks, failed) }.collect { (read, picks, failed) ->
                    reading.isVisible = read is GuideModel.Read.Reading
                    unread.isVisible = read is GuideModel.Read.Failed
                    rowsBox.isVisible = read is GuideModel.Read.Done
                    if (read is GuideModel.Read.Done && picks != null) show(read.now, picks)
                    failure.isVisible = failed != null && read is GuideModel.Read.Done
                    failure.setText(if (failed == GuideModel.Failure.UNWRITABLE) R.string.guide_ims_unwritable else R.string.guide_ims_unwritten)
                }
            }
        }
    }

    private fun show(now: ImPicks.Now, picks: ImPicks) {
        // read again with the page kept: a layout of the user's may have come or gone as pinyin's keyboard
        if (rows.isNotEmpty() && keyboardButtons.keys.toList() != choices(now)) unbuild()
        if (rows.isEmpty()) build(now)
        rendering = true
        for (row in rows) {
            val n = picks.number(row.im)
            row.box.isChecked = n != null
            row.number.text = n?.let { (CIRCLED + it - 1).toString() }
            ViewCompat.setStateDescription(row.box, n?.let { getString(R.string.guide_ims_ticked, it) })
            row.options?.isVisible = n != null
        }
        // the one tapped is checked already: check() from inside its own change made the group uncheck it after
        keyboardButtons[picks.keyboard]?.takeUnless { it.isChecked }?.let { keyboards?.check(it.id) }
        schemeButtons[picks.scheme]?.takeUnless { it.isChecked }?.let { schemes?.check(it.id) }
        luan17Note?.isVisible = picks.scheme == EngineSettings.LUAN17
        none.isVisible = picks.ims.isEmpty()
        rendering = false
    }

    /** Pinyin's keyboards; a layout of the user's in use shown too, kept, never picked anew. */
    private fun choices(now: ImPicks.Now): List<ImKeyboard> = ImPicks.keyboards(RustImKeyboards) + listOfNotNull(ImKeyboard.CUSTOM.takeIf { now.keyboard == it })

    private fun build(now: ImPicks.Now) {
        val ctx = requireContext()
        for (im in ImPicks.LISTED) {
            val box = MaterialCheckBox(ctx).apply {
                text = "${InputMethodNames.of(ctx, im, im)}\n${getString(DESCRIPTIONS.getValue(im))}"
                minHeight = ctx.dp(48)
                setOnCheckedChangeListener { _: CompoundButton, _: Boolean ->
                    if (!rendering) model.picks.value?.let { model.pick(it.toggle(im)) }
                }
            }
            val number = TextView(ctx).apply {
                textSize = 20f
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }
            val header = LinearLayout(ctx).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                addView(box, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
                addView(number)
            }
            val options = when (im) {
                InputMethodCatalog.PINYIN -> keyboardChoice(now)
                InputMethodCatalog.SHUANGPIN -> schemeChoice()
                else -> null
            }
            rowsBox.addView(header)
            options?.let(rowsBox::addView)
            rows += Row(im, box, number, options)
        }
    }

    private fun keyboardChoice(now: ImPicks.Now): View {
        val ctx = requireContext()
        val group = RadioGroup(ctx).apply { setPadding(ctx.dp(40), 0, 0, ctx.dp(8)) }
        group.addView(text(R.string.guide_ims_keyboard, 14f))
        for (keyboard in choices(now)) {
            group.addView(RadioButton(ctx).apply {
                id = View.generateViewId()
                keyboardButtons[keyboard] = this
                minHeight = ctx.dp(48)
                if (keyboard == ImKeyboard.CUSTOM) {
                    setText(R.string.guide_custom_kept)
                    isEnabled = false
                } else {
                    setText(PinyinKeyboard.of(keyboard).stringRes)
                }
                setOnCheckedChangeListener { _, checked ->
                    if (checked && !rendering) model.picks.value?.let { model.pick(it.copy(keyboard = keyboard)) }
                }
            })
        }
        keyboards = group
        return group
    }

    private fun schemeChoice(): View {
        val ctx = requireContext()
        val box = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(ctx.dp(40), 0, 0, ctx.dp(8))
        }
        val group = RadioGroup(ctx)
        group.addView(text(R.string.guide_ims_scheme, 14f))
        // 小鹤, the default, first; the user's own already on the phone too; none is added here
        for (scheme in ShuangpinNames.offered(ctx, model.picks.value?.scheme.orEmpty()).sortedByDescending { it == EngineSettings.XIAOHE }) {
            group.addView(RadioButton(ctx).apply {
                id = View.generateViewId()
                schemeButtons[scheme] = this
                minHeight = ctx.dp(48)
                text = ShuangpinNames.of(ctx, scheme) ?: scheme
                setOnCheckedChangeListener { _, checked ->
                    if (checked && !rendering) model.picks.value?.let { model.pick(it.copy(scheme = scheme)) }
                }
            })
        }
        box.addView(group)
        luan17Note = text(R.string.guide_luan17_note, 14f).also(box::addView)
        schemes = group
        return box
    }

    private fun unbuild() {
        rowsBox.removeAllViews()
        rows.clear()
        keyboards = null
        keyboardButtons.clear()
        schemes = null
        schemeButtons.clear()
        luan17Note = null
    }

    override fun onDestroyView() {
        unbuild()
        super.onDestroyView()
    }

    internal companion object {
        private const val CIRCLED = '①'

        /** A line each, telling apart the ones of a name (自然码 the table, not the 双拼 scheme). */
        val DESCRIPTIONS: Map<String, Int> = mapOf(
            InputMethodCatalog.PINYIN to R.string.guide_desc_pinyin,
            InputMethodCatalog.SHUANGPIN to R.string.guide_desc_shuangpin,
            InputMethodCatalog.WUBI to R.string.guide_desc_wubi,
            InputMethodCatalog.CANGJIE to R.string.guide_desc_cangjie,
            InputMethodCatalog.ZIRANMA to R.string.guide_desc_ziranma,
            InputMethodCatalog.ERBI to R.string.guide_desc_erbi,
            InputMethodCatalog.WUBI_PINYIN to R.string.guide_desc_wubi_pinyin,
            InputMethodCatalog.STROKE to R.string.guide_desc_stroke,
        )
    }
}
