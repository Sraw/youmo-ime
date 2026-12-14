/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.behavior

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.graphics.drawable.GradientDrawable
import android.os.Bundle
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.RadioButton
import android.widget.RadioGroup
import android.widget.ScrollView
import android.widget.TextView
import androidx.fragment.app.Fragment
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.rs.RustKeySettings
import org.fcitx.fcitx5.android.input.keyboard.KeyMarkPosition
import org.fcitx.fcitx5.android.scene.rules.KeyMarks.At
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp
import com.google.android.material.R as MaterialR

/**
 * 滑动图标位置: a way on picked, then one of nine places on a big key. A place another way on has is greyed and says
 * which, by the scene crate's mark_places (RustKeySettings.markPlaces), as iOS's and HarmonyOS's pages have it.
 */
class SwipeMarkPlacesFragment : Fragment() {

    private var way = 0
    private lateinit var body: LinearLayout

    override fun onCreateView(inflater: LayoutInflater, container: ViewGroup?, savedInstanceState: Bundle?): View {
        val ctx = requireContext()
        way = savedInstanceState?.getInt(WAY) ?: 0
        body = LinearLayout(ctx).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), dp(16), dp(16), dp(16))
        }
        return ScrollView(ctx).apply { addView(body) }
    }

    // 滑动方向 may have changed while away
    override fun onResume() {
        super.onResume()
        show()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putInt(WAY, way)
    }

    private fun show() {
        val ctx = requireContext()
        body.removeAllViews()
        val on = SwipeWays.switches.map { it.getValue() }
        val shown = on.indices.filter { on[it] }
        if (shown.isEmpty()) {
            body.addView(TextView(ctx).apply { setText(R.string.swipe_mark_places_none_on) })
            return
        }
        if (way !in shown) way = shown.first()
        body.addView(RadioGroup(ctx).apply {
            orientation = LinearLayout.HORIZONTAL
            for (w in shown) addView(RadioButton(ctx).apply {
                id = View.generateViewId()
                setText(SwipeWays.names[w])
                isChecked = w == way
                setOnCheckedChangeListener { _, checked ->
                    if (checked && way != w) {
                        way = w
                        // after the group's own change is done: the views it holds are dropped
                        post { show() }
                    }
                }
            })
        })
        val at = SwipeWays.positions.map { it.getValue().at }
        val holders = RustKeySettings.markPlaces(on, at)?.toMap().orEmpty()
        val diagram = SwipePlacesView(ctx, at[way], way, holders) { picked ->
            SwipeWays.positions[way].setValue(KeyMarkPosition.of(picked))
            show()
        }
        body.addView(diagram, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = ctx.dp(12) })
        body.addView(TextView(ctx).apply {
            setText(R.string.swipe_mark_places_note)
            setPadding(0, dp(12), 0, 0)
        })
    }

    private companion object {
        const val WAY = "way"
    }
}

/** A key drawn big with its eight places on it and 不显示 under it; [holders]: which way has each place. */
class SwipePlacesView(
    ctx: Context,
    private val picked: At,
    private val way: Int,
    private val holders: Map<At, Int?>,
    private val pick: (At) -> Unit,
) : LinearLayout(ctx) {

    private val accent = ctx.styledColor(android.R.attr.colorPrimary)
    private val outline = ctx.styledColor(MaterialR.attr.colorOutline)

    /** Each place's button, by its At; for tests. */
    val places = mutableMapOf<At, TextView>()

    private val face = object : FrameLayout(ctx) {
        private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = ctx.styledColor(MaterialR.attr.colorSurfaceVariant)
        }
        private val letter = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = ctx.styledColor(MaterialR.attr.colorOnSurfaceVariant)
            textSize = dp(44f)
            textAlign = Paint.Align.CENTER
        }
        private val box = RectF()

        init {
            setWillNotDraw(false)
        }

        override fun onDraw(canvas: Canvas) {
            box.set(0f, 0f, width.toFloat(), height.toFloat())
            canvas.drawRoundRect(box, dp(14f), dp(14f), paint)
            canvas.drawText("A", width / 2f, height / 2f - (letter.ascent() + letter.descent()) / 2, letter)
        }
    }

    init {
        orientation = VERTICAL
        addView(face, LayoutParams(LayoutParams.MATCH_PARENT, dp(200)))
        for ((at, gravity) in SPOTS) {
            val wrap = FrameLayout.LayoutParams.WRAP_CONTENT
            face.addView(place(at), FrameLayout.LayoutParams(wrap, wrap, gravity).apply { setMargins(dp(6), dp(6), dp(6), dp(6)) })
        }
        addView(place(At.None), LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT).apply {
            gravity = Gravity.CENTER_HORIZONTAL
            topMargin = dp(10)
        })
    }

    private fun place(at: At): TextView {
        val holder = holders[at]
        val chosen = at == picked
        val taken = !chosen && holder != null && holder != way
        val name = context.getString(KeyMarkPosition.of(at).stringRes)
        return TextView(context).apply {
            text = if (taken) name + "\n" + context.getString(R.string.swipe_mark_taken, context.getString(SwipeWays.names[holder!!])) else name
            gravity = Gravity.CENTER
            setPadding(dp(8), dp(4), dp(8), dp(4))
            background = GradientDrawable().apply {
                cornerRadius = dp(6f)
                setColor(if (chosen) (accent and 0xFFFFFF) or 0x4D000000 else context.styledColor(MaterialR.attr.colorSurface))
                setStroke(dp(1), if (chosen) accent else outline)
            }
            isEnabled = !taken
            isSelected = chosen
            alpha = if (taken) 0.45f else 1f
            setOnClickListener { if (!taken && !chosen) pick(at) }
        }.also { places[at] = it }
    }

    private companion object {
        val SPOTS = listOf(
            At.TopLeft to (Gravity.TOP or Gravity.START), At.Top to (Gravity.TOP or Gravity.CENTER_HORIZONTAL),
            At.TopRight to (Gravity.TOP or Gravity.END), At.Left to (Gravity.CENTER_VERTICAL or Gravity.START),
            At.Right to (Gravity.CENTER_VERTICAL or Gravity.END), At.BottomLeft to (Gravity.BOTTOM or Gravity.START),
            At.Bottom to (Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL), At.BottomRight to (Gravity.BOTTOM or Gravity.END),
        )
    }
}
