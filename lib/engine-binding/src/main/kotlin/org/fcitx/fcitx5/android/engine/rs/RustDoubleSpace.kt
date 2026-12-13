/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

/** 连按两下空格, by the board crate's `double_space` (keys_door.rs's op 30); a plain space where the library did not load. */
object RustDoubleSpace {
    /** What a pair's second space does, `double_space::DoubleSpace`'s order. */
    enum class Second { Space, Replace, Type }

    /** Whether a space tapped [sinceLastMs] after the last one (negative: none, or another key between) is a pair's second; [address] a URL's or a mail's field. */
    fun twice(sinceLastMs: Long, on: Boolean, english: Boolean, rawKeys: Boolean, address: Boolean): Boolean =
        KeyPolicyDoor.ask(OP) { number(0).number(sinceLastMs).flag(on).flag(english).flag(rawKeys).flag(address) }?.flag() == true

    /** Once the first space's commit landed: [before] the unit before the cursor, null for none. */
    fun second(composing: Boolean, before: Char?): Second =
        KeyPolicyDoor.ask(OP) { number(1).flag(composing).number(before?.code ?: -1) }?.let { Second.entries[it.number()] } ?: Second.Space

    /** The text of the setting's [choice] (`double_space`), half-width without [chineseMarks] (英文标点); null for off. */
    fun text(choice: String, chineseMarks: Boolean): String? = KeyPolicyDoor.ask(OP) { number(2).text(choice).flag(chineseMarks) }?.text()

    private const val OP = 30
}
