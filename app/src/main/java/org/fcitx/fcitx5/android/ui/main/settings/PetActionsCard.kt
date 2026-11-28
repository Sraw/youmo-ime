/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.View
import android.widget.ImageView
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import com.google.android.material.R as MaterialR
import com.google.android.material.snackbar.Snackbar
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.input.keyboard.KeyShortcutLooks
import org.fcitx.fcitx5.android.input.pet.PetActionStore
import org.fcitx.fcitx5.android.input.pet.PetActionStore.Gesture
import org.fcitx.fcitx5.android.input.pet.PetSpotStore
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcutPages
import org.fcitx.fcitx5.android.scene.pet.Pet
import org.fcitx.fcitx5.android.ui.main.settings.cards.ChoiceCard
import org.fcitx.fcitx5.android.ui.main.settings.cards.settingsCard
import org.fcitx.fcitx5.android.ui.main.settings.search.PageEntry
import org.fcitx.fcitx5.android.utils.styledColor
import splitties.dimensions.dp
import splitties.views.dsl.core.add
import splitties.views.dsl.core.horizontalLayout
import splitties.views.dsl.core.lParams
import splitties.views.dsl.core.matchParent
import splitties.views.dsl.core.verticalLayout
import splitties.views.dsl.core.wrapContent

/**
 * 按键字符和快捷键's 宠物 card: what tapping, double-tapping and swiping a pet standing on the keyboard run, and its place
 * forgotten. An app setting, not the theme's: a theme only says how the pet looks. [changed] redraws the page.
 */
internal class PetActionsCard(
    private val changed: () -> Unit,
    private val show: (AlertDialog.Builder) -> AlertDialog,
) {

    fun view(ctx: Context): View {
        val actions = load()
        val on = standing()
        val box = ctx.verticalLayout {
            val pad = ctx.dp(PopupOverridesFragment.KEY_CARD_PAD_DP)
            setPadding(pad, pad, pad, pad)
            add(TextView(ctx).apply {
                setText(R.string.pet_actions)
                textSize = 14f
                setTextColor(ctx.styledColor(android.R.attr.colorPrimary))
            }, lParams(matchParent))
            add(note(ctx, ctx.getString(R.string.pet_actions_summary)), lParams(matchParent) { topMargin = ctx.dp(4) })
            if (!on) add(note(ctx, ctx.getString(R.string.pet_actions_off)), lParams(matchParent) { topMargin = ctx.dp(8) })
            for (g in Gesture.entries) add(row(ctx, actions, g, on), lParams(matchParent) { topMargin = ctx.dp(6) })
            add(resetRow(ctx), lParams(matchParent) { topMargin = ctx.dp(6) })
        }
        return settingsCard(ctx).apply { addView(box) }
    }

    /** 「轻点　剪贴板」: greyed and not taken where no pet stands on the keyboard. */
    private fun row(ctx: Context, actions: PetActionStore, g: Gesture, on: Boolean): View {
        val name = ctx.getString(nameOf(g))
        val command = actions[g]
        val said = command?.let { ctx.getString(KeyShortcutLooks.of(it).label) } ?: ctx.getString(R.string.pet_gesture_none)
        return ctx.horizontalLayout {
            tag = ROW + g.id
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = ctx.dp(ROW_DP)
            setPadding(ctx.dp(8), 0, ctx.dp(8), 0)
            if (command != null) {
                background = GradientDrawable().apply {
                    cornerRadius = ctx.dp(8).toFloat()
                    setStroke(ctx.dp(1), ctx.styledColor(android.R.attr.colorPrimary))
                }
            }
            foreground = ctx.obtainStyledAttributes(intArrayOf(android.R.attr.selectableItemBackground)).run { getDrawable(0).also { recycle() } }
            add(note(ctx, name).apply {
                setTextColor(ctx.styledColor(MaterialR.attr.colorOnSurface))
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }, lParams(ctx.dp(ROW_NAME_DP), wrapContent))
            if (command != null) add(icon(ctx, command), lParams(ctx.dp(ICON_DP), ctx.dp(ICON_DP)) { marginEnd = ctx.dp(8) })
            add(note(ctx, said).apply { importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO }, lParams(0, wrapContent) { weight = 1f })
            contentDescription = "$name, $said"
            if (command != null) ViewCompat.setStateDescription(this, ctx.getString(R.string.edited_x, name))
            isEnabled = on
            alpha = if (on) 1f else DISABLED_ALPHA
            setOnClickListener { v -> pick(v, g) }
        }
    }

    private fun resetRow(ctx: Context): View {
        val set = !spots().isEmpty
        return note(ctx, ctx.getString(R.string.pet_spots_reset)).apply {
            tag = RESET
            gravity = Gravity.CENTER_VERTICAL
            minHeight = ctx.dp(ROW_DP)
            setPadding(ctx.dp(8), 0, ctx.dp(8), 0)
            setTextColor(ctx.styledColor(if (set) android.R.attr.colorPrimary else MaterialR.attr.colorOnSurfaceVariant))
            contentDescription = ctx.getString(R.string.pet_spots_reset) + ", " + ctx.getString(R.string.pet_spots_reset_summary)
            isEnabled = set
            alpha = if (set) 1f else DISABLED_ALPHA
            foreground = ctx.obtainStyledAttributes(intArrayOf(android.R.attr.selectableItemBackground)).run { getDrawable(0).also { recycle() } }
            setOnClickListener { v ->
                resetSpots()
                Snackbar.make(v, R.string.pet_spots_reset_done, Snackbar.LENGTH_SHORT).show()
                changed()
            }
        }
    }

    private fun pick(v: View, g: Gesture) {
        val ctx = v.context
        val now = load()
        if (now.newer) return Snackbar.make(v, R.string.pet_actions_newer, Snackbar.LENGTH_LONG).show()
        val commands = listOf<KeyCommand?>(null) + PetActionStore.OFFERED
        val names = commands.map { c -> c?.let { ctx.getString(KeyShortcutLooks.of(it).label) } ?: ctx.getString(R.string.pet_gesture_none) }
        show(
            AlertDialog.Builder(ctx)
                .setTitle(nameOf(g))
                .setSingleChoiceItems(names.toTypedArray(), commands.indexOf(now[g])) { d, i ->
                    save(load().with(g, commands[i]))
                    d.dismiss()
                    changed()
                }
                .setNegativeButton(android.R.string.cancel, null),
        )
    }

    private fun icon(ctx: Context, command: KeyCommand) = ImageView(ctx).apply {
        setImageDrawable(ContextCompat.getDrawable(ctx, KeyShortcutLooks.of(command).icon)?.mutate()?.apply { setTint(ctx.styledColor(MaterialR.attr.colorOnSurface)) })
        scaleType = ImageView.ScaleType.FIT_CENTER
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    private fun note(ctx: Context, s: String) = TextView(ctx).apply {
        text = s
        textSize = 14f
        setTextColor(ctx.styledColor(MaterialR.attr.colorOnSurfaceVariant))
    }

    companion object {
        private val prefs get() = AppPrefs.getInstance().internal

        fun load(): PetActionStore = PetActionStore.parse(prefs.petActions.getValue())

        /** Nothing written where [value] is a later version's. */
        fun save(value: PetActionStore) {
            if (!value.newer) prefs.petActions.setValue(value.serialize())
        }

        fun spots(): PetSpotStore = PetSpotStore.parse(prefs.petSpots.getValue())

        fun resetSpots() {
            val s = spots()
            if (!s.newer) prefs.petSpots.setValue(s.cleared().serialize())
        }

        /** The gestures set. */
        fun edited(): Int = load().let { s -> Gesture.entries.count { s[it] != null } }

        fun badge(card: ChoiceCard) {
            card.edited = edited()
            card.editedSaid = R.string.pet_actions_card_edited
        }

        fun resetAll() {
            save(PetActionStore.Empty)
        }

        /** Whether the theme in use has a pet standing on the keyboard, and the user lets it. */
        fun standing(): Boolean =
            ThemeManager.prefs.petAbove.getValue() && (ThemeManager.activeOrNull as? Theme.Pack)?.drawn?.pet?.place == Pet.Place.ABOVE

        /** 「宠物 · 轻点」 and the rest, for the settings' search. */
        fun entries(ctx: Context): List<PageEntry> =
            Gesture.entries.map { PageEntry(listOf(R.string.pet_actions, nameOf(it)).joinToString(" · ", transform = ctx::getString), ROW + it.id) } +
                PageEntry(ctx.getString(R.string.pet_spots_reset), RESET)

        const val FORM = "pet"

        /** The card has no keys, so it is no page of KeyShortcutPages. */
        val PAGE = KeyShortcutPages.Page(FORM, emptyList())

        const val ROW = "view:keys/pet/"
        const val RESET = "view:keys/pet/reset"
        const val GLYPH_ROWS = 2
        private const val ROW_DP = 48
        private const val ROW_NAME_DP = 88
        private const val ICON_DP = 24
        private const val DISABLED_ALPHA = 0.5f

        fun nameOf(g: Gesture) = when (g) {
            Gesture.TAP -> R.string.pet_gesture_tap
            Gesture.DOUBLE -> R.string.pet_gesture_double
            Gesture.SWIPE -> R.string.pet_gesture_swipe
        }
    }
}
