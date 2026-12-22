/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar.ui

import android.content.Context
import android.view.View
import android.view.ViewGroup
import android.widget.Space
import androidx.core.view.updateLayoutParams
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.input.bar.BarIcons
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import splitties.dimensions.dp
import splitties.views.dsl.constraintlayout.before
import splitties.views.dsl.constraintlayout.centerVertically
import splitties.views.dsl.constraintlayout.constraintLayout
import splitties.views.dsl.constraintlayout.endOfParent
import splitties.views.dsl.constraintlayout.lParams
import splitties.views.dsl.constraintlayout.startOfParent
import splitties.views.dsl.core.Ui
import splitties.views.dsl.core.add

class CandidateUi(override val ctx: Context, theme: Theme, private val horizontalView: View) : Ui {

    val expandButton = ToolButton(ctx, BarIcons.CANDIDATES_EXPAND, theme).apply {
        id = R.id.expand_candidate_btn
        visibility = View.INVISIBLE
        fixIconSize(ctx.dp(KawaiiBarComponent.ICON_DP))
    }

    // shown with 联想's words alone
    val dropPredictionsButton = ToolButton(ctx, BarIcons.PREDICTIONS_CLOSE, theme).apply {
        id = R.id.drop_predictions_btn
        visibility = View.GONE
        contentDescription = ctx.getString(R.string.drop_predictions)
        fixIconSize(ctx.dp(KawaiiBarComponent.ICON_DP))
    }

    // while pinyin is typed on a keyboard with aux codes; lit while one is typed
    val auxCodeButton = ToolButton(ctx, BarIcons.PREDICTIONS_CLOSE, theme).apply {
        id = R.id.aux_code_btn
        visibility = View.GONE
        contentDescription = ctx.getString(R.string.aux_code_button)
        setGlyph(ctx.getString(R.string.aux_code_glyph))
        // a function key's colours, as 分词 and ⌫: a bare glyph at the words' end was read as one more word
        setChip(theme.altKeyBackgroundColor, theme.altKeyTextColor, theme.accentKeyBackgroundColor, theme.accentKeyTextColor)
        setOn(false)
        fixIconSize(ctx.dp(AUX_GLYPH_DP))
    }

    // 筛选方式 is tones while lines are drawn on the keys: seen by the trail's colour, said here by a screen reader alone
    val tonesSaid = View(ctx).apply {
        visibility = View.GONE
        contentDescription = ctx.getString(R.string.filter_tones_said)
    }

    // turned off from here as a character is written
    val handwritingButton = ToolButton(ctx, BarIcons.HANDWRITING, theme).apply {
        id = R.id.candidate_handwriting_btn
        visibility = View.GONE
        contentDescription = ctx.getString(R.string.handwriting)
        fixIconSize(ctx.dp(KawaiiBarComponent.ICON_DP))
    }

    // a pet sunk into the bar's end stands here, inside ⌄
    private val petRoom = Space(ctx).apply { visibility = View.GONE }

    // a button that moves under the thumb is tapped wrongly: what is always there sits outermost, the words narrow instead
    override val root = ctx.constraintLayout {
        // never narrower than a 40 dp touch target
        add(expandButton, lParams(dp(KawaiiBarComponent.buttonWidthDp(ctx)), dp(KawaiiBarComponent.heightDp(ctx))) {
            centerVertically()
            endOfParent()
        })
        // 0 is ConstraintLayout's "fill the constraints": none, it is gone
        add(petRoom, lParams(1, dp(KawaiiBarComponent.heightDp(ctx))) {
            centerVertically()
            before(expandButton)
        })
        add(handwritingButton, lParams(dp(KawaiiBarComponent.buttonWidthDp(ctx)), dp(KawaiiBarComponent.heightDp(ctx))) {
            centerVertically()
            before(petRoom)
        })
        // never shown with ×: 联想 has nothing typed
        add(auxCodeButton, lParams(dp(KawaiiBarComponent.buttonWidthDp(ctx)), dp(KawaiiBarComponent.heightDp(ctx))) {
            centerVertically()
            before(handwritingButton)
        })
        add(dropPredictionsButton, lParams(dp(KawaiiBarComponent.buttonWidthDp(ctx)), dp(KawaiiBarComponent.heightDp(ctx))) {
            centerVertically()
            before(auxCodeButton)
        })
        // under the words, which keep their place and their touches
        add(tonesSaid, lParams(dp(TONES_SAID_DP), dp(KawaiiBarComponent.heightDp(ctx))) {
            centerVertically()
            startOfParent()
        })
        add(horizontalView, lParams {
            centerVertically()
            startOfParent()
            before(dropPredictionsButton)
        })
    }

    /** The words give a pet in the bar [startPx] at their start, [endPx] between them and ⌄. */
    fun petRoom(startPx: Int, endPx: Int) {
        petRoom.visibility = if (endPx > 0) View.VISIBLE else View.GONE
        if (endPx > 0 && petRoom.layoutParams.width != endPx) petRoom.updateLayoutParams { width = endPx }
        val words = horizontalView.layoutParams as ViewGroup.MarginLayoutParams
        if (words.marginStart != startPx) horizontalView.updateLayoutParams<ViewGroup.MarginLayoutParams> { marginStart = startPx }
    }

    private companion object {
        // a little under the icons' 20 dp, inside its block
        const val AUX_GLYPH_DP = 17
        const val TONES_SAID_DP = 16
    }
}
