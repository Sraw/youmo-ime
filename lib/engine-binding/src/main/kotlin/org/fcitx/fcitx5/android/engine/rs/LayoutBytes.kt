/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.scene.keys.KeyboardVariant
import org.fcitx.fcitx5.android.scene.keys.NodeFacts
import org.fcitx.fcitx5.android.scene.layout.Cell
import org.fcitx.fcitx5.android.scene.layout.Condition
import org.fcitx.fcitx5.android.scene.layout.Direction
import org.fcitx.fcitx5.android.scene.layout.Face
import org.fcitx.fcitx5.android.scene.layout.Fragment
import org.fcitx.fcitx5.android.scene.layout.Gap
import org.fcitx.fcitx5.android.scene.layout.Include
import org.fcitx.fcitx5.android.scene.layout.Key
import org.fcitx.fcitx5.android.scene.layout.KeyAttrs
import org.fcitx.fcitx5.android.scene.layout.KeyData
import org.fcitx.fcitx5.android.scene.layout.Layout
import org.fcitx.fcitx5.android.scene.layout.LayoutCheck
import org.fcitx.fcitx5.android.scene.layout.LayoutMeta
import org.fcitx.fcitx5.android.scene.layout.Letters
import org.fcitx.fcitx5.android.scene.layout.MenuItem
import org.fcitx.fcitx5.android.scene.layout.OnSplit
import org.fcitx.fcitx5.android.scene.layout.PackLayouts
import org.fcitx.fcitx5.android.scene.layout.Part
import org.fcitx.fcitx5.android.scene.layout.Popup
import org.fcitx.fcitx5.android.scene.layout.Row
import org.fcitx.fcitx5.android.scene.layout.RowSplit
import org.fcitx.fcitx5.android.scene.layout.Slot
import org.fcitx.fcitx5.android.scene.layout.Text
import org.fcitx.fcitx5.android.scene.layout.Variant
import org.fcitx.fcitx5.android.scene.layout.Width

// each in files_bytes.rs's order

private const val KEY = 0
private const val GAP = 1

internal fun FileIn.layout(): Layout = Layout(
    id = text(),
    name = text(),
    family = text(),
    columns = number(),
    onSplit = OnSplit.entries[tag()],
    defaults = attrs(),
    parts = list(::part),
    preview = flag(),
    popups = flag(),
    basedOn = textOpt(),
    meta = opt { LayoutMeta(textOpt(), textOpt(), textOpt(), textOpt(), textOpt()) },
    pads = opt(::texts),
)

private fun FileIn.part(): Part = if (tag() == 0) Include(text(), condition(), int()) else row()

internal fun FileIn.fragments(): Map<String, Fragment> = list { text() to Fragment(text(), attrs(), list(::row)) }.toMap()

private fun FileIn.row() = Row(
    id = textOpt(),
    indent = number(),
    endIndent = number(),
    height = number(),
    condition = condition(),
    split = RowSplit.entries[tag()],
    defaults = attrs(),
    cells = list(::cell),
    line = int(),
)

private fun FileIn.cell(): Cell = when (tag()) {
    KEY -> Key(
        id = text(),
        condition = condition(),
        attrs = attrs(),
        popup = opt(::popup),
        menu = list { MenuItem(text(), textOpt(), text()) },
        line = int(),
        variants = list { Variant(condition() ?: error("a variant of no when="), attrs(), int()) },
        letters = opt { Letters(texts()) },
        lean = opt(::flag),
        place = opt(::int),
    )
    GAP -> Gap(textOpt(), width(), condition(), int())
    else -> Slot(
        id = textOpt(),
        kind = text(),
        width = width(),
        rows = int(),
        face = Face.entries[tag()],
        look = textOpt(),
        classes = texts(),
        condition = condition(),
        line = int(),
        list = textOpt(),
        direction = Direction.entries[tag()],
        show = int(),
    )
}

private fun FileIn.popup() = Popup(text(), textOpt(), list { text() to textOpt() }, textMap())

private fun FileIn.condition(): Condition? =
    opt { Condition(list { list { Condition.Term(text(), opt { texts().toSet() }, flag()) } }) }

private fun FileIn.width(): Width = opt(::number)?.let { Width.Units(it) } ?: Width.Fill

private fun FileIn.shown(): Text? = opt { if (tag() == 0) Text.Literal(text()) else Text.Binding(text(), textOpt()) }

private val NO_ATTRS = KeyAttrs()

private fun FileIn.attrs(): KeyAttrs = if (!flag()) {
    NO_ATTRS
} else {
    KeyAttrs(
        width = opt(::width),
        rows = opt(::int),
        label = shown(),
        alt = shown(),
        icon = shown(),
        kind = textOpt(),
        role = textOpt(),
        classes = opt(::texts),
        textSize = opt(::number),
        compactTextScale = opt(::number),
        bold = opt(::flag),
        face = opt { Face.entries[tag()] },
        margin = opt(::flag),
        a11y = shown(),
        sound = textOpt(),
        badge = shown(),
        actions = textMap(),
        shortcut = textOpt(),
        mark = opt(::flag),
        splitAfter = opt(::flag),
    )
}

internal fun FileIn.findings(): List<LayoutCheck.Finding> = list { LayoutCheck.Finding(int(), text(), texts()) }

internal fun FileIn.report() = LayoutCheck.Report(findings(), findings(), textOpt(), texts(), texts(), texts(), text(), textMap())

internal fun FileIn.drawn(): LayoutDrawn = if (tag() != 0) {
    LayoutDrawn.Not(text(), texts(), findings(), textOpt(), opt { LayoutDrawn.Refused(layout(), fragments(), text()) })
} else {
    LayoutDrawn.Done(
        layout = layout(),
        fragments = fragments(),
        base = text(),
        fallback = text(),
        nodes = list {
            text() to NodeFacts(textOpt(), textOpt(), flag(), opt(::popup), textOpt(), textOpt(), int(), flag(), flag())
        },
        form = KeyboardVariant.Form.entries[tag()],
        ignored = list { KeyData.Ignored(text(), int(), text(), text()) },
        typed = text(),
        tables = textMap(),
        texts = LayoutDrawn.Texts(text(), textMap()),
    )
}

internal fun FileIn.converted(): PackLayouts.Converted = if (!flag()) {
    PackLayouts.Converted.Not(text())
} else {
    PackLayouts.Converted.Done(text(), text(), text(), textMap(), findings(), text(), texts(), flag())
}
