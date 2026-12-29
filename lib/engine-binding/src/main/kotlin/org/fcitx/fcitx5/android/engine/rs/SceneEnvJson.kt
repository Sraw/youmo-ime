/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.KeyStyleOver
import org.fcitx.fcitx5.android.scene.engine.LetterCase
import org.fcitx.fcitx5.android.scene.engine.MarkContent
import org.fcitx.fcitx5.android.scene.engine.Shift
import org.fcitx.fcitx5.android.scene.keys.ScrollItem
import org.fcitx.fcitx5.android.scene.rules.KeyMarks
import org.fcitx.fcitx5.android.scene.rules.SplitKeyboard

/** An [Env] as the JSON the Rust scene is told what to draw in by (its env_json.rs). */
internal object SceneEnvJson {
    // an app's own texts are in it (the return key's label), which may hold half a character
    fun write(env: Env): String = buildString(1024) {
        obj {
            num("width", env.width)
            num("height", env.height)
            num("density", env.density)
            bool("landscape", env.landscape)
            bool("compact", env.compact)
            env.floating?.let { num("floating", it) }
            bool("split", env.split)
            str("oneHanded", dock(env.oneHanded))
            str("dock", dock(env.dock))
            bool("dark", env.dark)
            bool("flat", env.flat)
            member("input") { input(env) }
            str("shift", SHIFTS.getValue(env.shift))
            member("texts") { texts(env) }
            member("marks") { marks(env) }
            member("states") { obj { env.states.forEach { (id, s) -> member(id) { strings(s.map { it.xml }) } } } }
            env.board?.let { str("board", it) }
            env.base?.let { str("base", it) }
            env.typed?.let { member("typed") { strings(it) } }
            env.scrollItems?.let { items ->
                member("scrollItems") {
                    obj {
                        items.forEach { (id, list) ->
                            member(id) {
                                append('[')
                                list.forEachIndexed { i, item ->
                                    if (i > 0) append(',')
                                    obj {
                                        when (item) {
                                            is ScrollItem.Command -> str("command", item.key)
                                            is ScrollItem.Text -> {
                                                str("text", item.text)
                                                bool("asIs", item.asIs)
                                            }
                                            is ScrollItem.Variables -> str("variables", item.text)
                                        }
                                    }
                                }
                                append(']')
                            }
                        }
                    }
                }
            }
            env.keyStyle?.let { k ->
                member("keyStyle") {
                    obj {
                        k.across?.let { member("across") { level(it) } }
                        k.upDown?.let { member("upDown") { level(it) } }
                        k.radiusDp?.let { num("radiusDp", it) }
                        bool("flat", k.flat)
                    }
                }
            }
        }
    }.wellFormed()

    private fun StringBuilder.input(env: Env) = obj {
        val i = env.input
        opt("ime", i.ime)
        opt("scheme", i.scheme)
        member("schemeTypes") { strings(i.schemeTypes) }
        opt("table", i.table)
        opt("tableExtra", i.tableExtra)
        bool("roots", i.roots)
        opt("field", i.field)
        opt("action", i.action)
        bool("voice", i.voice)
        bool("holdVoice", i.holdVoice)
        bool("langKey", i.langKey)
        bool("composing", i.composing)
        bool("lookingUp", i.lookingUp)
        bool("tableLookUp", i.tableLookUp)
        opt("pad", i.pad)
        bool("underBackspaceOnTop", i.underBackspaceOnTop)
        bool("filterTones", i.filterTones)
        bool("filterKinds", i.filterKinds)
        bool("filterSingles", i.filterSingles)
        bool("filterStrokes", i.filterStrokes)
    }

    private fun StringBuilder.texts(env: Env) = obj {
        val t = env.texts
        str("imeName", t.imeName)
        str("comma", t.comma)
        str("period", t.period)
        str("returnLabel", t.returnLabel)
        str("returnIcon", t.returnIcon)
        str("confirm", t.confirm)
        str("back", t.back)
        bool("keepUppercase", t.keepUppercase)
        str("letterCase", CASES.getValue(t.letterCase))
        member("alts") { t.alts?.let { map(it) } ?: append("null") }
        member("punctuation") { map(t.punctuation) }
        member("nineLetters") { map(t.nineLetters) }
        member("other") { map(t.other) }
        str("a11yGrouped", t.a11yGrouped)
        str("a11ySpace", t.a11ySpace)
    }

    private fun StringBuilder.marks(env: Env) = obj {
        val m = env.marks
        str("upAt", AT.getValue(m.upAt))
        str("downAt", AT.getValue(m.downAt))
        bool("symbols", m.symbols)
        bool("charShortcuts", m.charShortcuts)
        bool("upOn", m.upOn)
        bool("downOn", m.downOn)
        bool("firstUp", m.firstUp)
        // only when on: with both off the env is byte for byte the one before the sides
        if (m.leftOn || m.rightOn) {
            str("leftAt", AT.getValue(m.leftAt))
            str("rightAt", AT.getValue(m.rightAt))
            bool("leftOn", m.leftOn)
            bool("rightOn", m.rightOn)
        }
        if (m.nineOne.isNotEmpty()) member("nineOne") { strings(m.nineOne) }
        member("shortcuts") {
            obj {
                m.shortcuts.forEach { (name, c) ->
                    member(name) {
                        obj {
                            when (c) {
                                is MarkContent.Icon -> str("icon", c.name)
                                is MarkContent.Symbol -> str("symbol", c.text)
                                is MarkContent.Text -> {
                                    str("text", c.text)
                                    c.shorter?.let { str("shorter", it) }
                                    c.shortest?.let { str("shortest", it) }
                                    if (c.sign != MarkContent.Text.SIGN) str("sign", c.sign.name)
                                    bool("named", c.named)
                                }
                                MarkContent.Empty -> Unit
                            }
                        }
                    }
                }
            }
        }
        member("user") { strings(m.user) }
    }

    private fun StringBuilder.level(l: KeyStyleOver.Level) = obj {
        num("portrait", l.portrait.toDouble())
        num("landscape", l.landscape.toDouble())
    }

    // every member ends in a comma, the last one taken off as the object closes
    private inline fun StringBuilder.obj(members: StringBuilder.() -> Unit) {
        append('{')
        members()
        if (this[length - 1] == ',') setLength(length - 1)
        append('}')
    }

    private inline fun StringBuilder.member(name: String, value: StringBuilder.() -> Unit) {
        key(name)
        value()
        append(',')
    }

    private fun StringBuilder.key(name: String) {
        quoted(name)
        append(':')
    }

    private fun StringBuilder.num(name: String, v: Double) {
        key(name)
        append(v)
        append(',')
    }

    private fun StringBuilder.bool(name: String, v: Boolean) {
        key(name)
        append(v)
        append(',')
    }

    private fun StringBuilder.str(name: String, v: String) {
        key(name)
        quoted(v)
        append(',')
    }

    private fun StringBuilder.opt(name: String, v: String?) {
        key(name)
        if (v == null) append("null") else quoted(v)
        append(',')
    }

    private fun StringBuilder.strings(v: Collection<String>) {
        append('[')
        v.forEachIndexed { i, s ->
            if (i > 0) append(',')
            quoted(s)
        }
        append(']')
    }

    private fun StringBuilder.map(m: Map<String, String>) = obj { m.forEach { (k, v) -> str(k, v) } }

    private fun StringBuilder.quoted(s: String) {
        append('"')
        for (c in s) {
            when {
                c == '"' -> append("\\\"")
                c == '\\' -> append("\\\\")
                c < ' ' -> append("\\u").append(c.code.toString(HEX).padStart(4, '0'))
                else -> append(c)
            }
        }
        append('"')
    }

    private const val HEX = 16

    private fun dock(d: SplitKeyboard.Dock) = d.name.lowercase()

    private val SHIFTS = mapOf(Shift.None to "none", Shift.Once to "once", Shift.Lock to "lock")
    private val CASES = mapOf(LetterCase.Lower to "lower", LetterCase.Shift to "shift", LetterCase.Upper to "upper")
    private val AT = mapOf(
        KeyMarks.At.TopRight to "top-right", KeyMarks.At.BottomRight to "bottom-right", KeyMarks.At.TopLeft to "top-left",
        KeyMarks.At.BottomLeft to "bottom-left", KeyMarks.At.Top to "top", KeyMarks.At.Bottom to "bottom", KeyMarks.At.Left to "left",
        KeyMarks.At.Right to "right", KeyMarks.At.None to "none",
    )
}
