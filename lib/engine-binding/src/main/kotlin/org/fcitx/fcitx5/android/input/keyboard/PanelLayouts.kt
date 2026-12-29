/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.engine.rs.KeyPolicyDoor
import org.fcitx.fcitx5.android.engine.rs.Packed
import org.fcitx.fcitx5.android.engine.rs.custom

/**
 * The number keyboard's and symbol panel's layout, one choice each for every input method; the board crate's `panel_layouts`
 * decides. Where the library did not load the app's are drawn.
 */
object PanelLayouts {

    enum class Panel(val family: String) {
        NUMBER("number"),
        SYMBOLS("symbols"),
        ;

        companion object {
            /** Null for an input method's (letters, grouped, nine). */
            fun of(family: String?): Panel? = entries.firstOrNull { it.family == family }
        }
    }

    /** [choice] where of the panel's family and drawn; null for the app's. A choice not drawn is left as is (读不出，暂用内置的). */
    fun drawn(panel: Panel, choice: CustomChoice?): CustomChoice? =
        choice?.takeIf { KeyPolicyDoor.ask(DRAWN) { number(panel.ordinal).custom(it) }?.flag() == true }

    /** Chosen but not [drawn]: 读不出，暂用内置的. */
    fun unread(panel: Panel, chosen: String, choice: CustomChoice?): Boolean = chosen.isNotEmpty() && drawn(panel, choice) == null

    /** Back on the app's as it is deleted. */
    fun usedBy(chosen: Map<Panel, String>, id: String): List<Panel> = ask(0, chosen) { text(id) }?.all { panel() }.orEmpty()

    /** Its family's; one that does not read at all, the panel that chose it; none for letters. */
    fun listedUnder(family: String?, id: String, chosen: Map<Panel, String>): Panel? =
        ask(1, chosen) { text(family).text(id) }?.all { panel() }?.firstOrNull()

    /** None of the layouts listed under it: its file gone (a backup without it), or another family's now. */
    fun missing(panel: Panel, chosen: Map<Panel, String>, listed: Map<String, Panel?>): Boolean = ask(2, chosen) {
        number(panel.ordinal).number(listed.size)
        listed.forEach { (id, under) -> text(id).number(under?.ordinal ?: -1) }
    }?.flag() == true

    private inline fun ask(kind: Int, chosen: Map<Panel, String>, values: Packed.() -> Unit) = KeyPolicyDoor.ask(CHOSEN) {
        number(kind).number(chosen.size)
        chosen.forEach { (panel, id) -> number(panel.ordinal).text(id) }
        values()
    }

    private fun Packed.Reader.panel() = Panel.entries[number()]

    // layouts_door.rs's
    private const val DRAWN = 548
    private const val CHOSEN = 549
}
