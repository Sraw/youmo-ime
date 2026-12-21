/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.shortcut

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot.Command
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot.Empty
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot.First
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot.Text
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SwipeSlotsTest {

    private val selectAll = Command(KeyCommand.SelectAll)
    private val copy = Command(KeyCommand.Copy)
    private val space = SwipeSlots.functionKey("space")
    private val backspace = SwipeSlots.functionKey("backspace")

    @Test
    fun byDefaultALetterHasItsFirstUpItsShortcutDown() {
        val s = SwipeSlots.Default
        assertEquals(First, s.resolve("full/a", up = true))
        assertEquals(selectAll, s.resolve("full/a", up = false))
        assertEquals("no shortcut preset", Empty, s.resolve("full/q", up = false))
        assertEquals(SwipeSlot.of(KeyShortcutPreset.of("t9/2")), s.resolve("t9/2", up = false))
        assertEquals(First, s.resolve("zy9/3", up = true))
    }

    @Test
    fun aFunctionKeyHasItsOwnPresetsEitherOrientation() {
        for (s in listOf(SwipeSlots.Default, SwipeSlots.Default.applied(SwipeOrientation.FirstDown))) {
            assertEquals(Command(KeyCommand.EditMenu), s.resolve(space, up = true))
            assertEquals(Empty, s.resolve(space, up = false))
            assertEquals(Command(KeyCommand.Clear), s.resolve(backspace, up = true))
            assertEquals(Command(KeyCommand.Restore), s.resolve(backspace, up = false))
        }
    }

    @Test
    fun firstDownSwapsTheCharacterKeysPresets() {
        val s = SwipeSlots.Default.applied(SwipeOrientation.FirstDown)
        assertEquals(selectAll, s.resolve("full/a", up = true))
        assertEquals(First, s.resolve("full/a", up = false))
    }

    @Test
    fun aSlotAtItsPresetIsNotKept() {
        val s = SwipeSlots.Default.with("full/a", up = true, Text("你好"))
        assertTrue(s.isSet("full/a"))
        assertEquals(Text("你好"), s.resolve("full/a", up = true))
        val back = s.with("full/a", up = true, First)
        assertFalse(back.isSet("full/a"))
        assertEquals(SwipeSlots.Default, back)
    }

    @Test
    fun roundTripsThroughText() {
        val s = SwipeSlots.Default.applied(SwipeOrientation.FirstDown)
            .with("full/q", up = false, Text("a\tb\nc\\d\re"))
            .with("full/a", up = true, Empty)
            .with("t9/5", up = false, copy)
            .with(space, up = false, First)
        val text = s.serialize()
        assertTrue(text, text.startsWith("@1\tfirst-down\n"))
        assertEquals(s, SwipeSlots.parse(text))
        assertEquals(s, SwipeSlots.parse(text.replace("\n", "\r\n")))
    }

    @Test
    fun parseSkipsWhatItCannotRead() {
        val s = SwipeSlots.parse("garbage\nfull/a.up\tno-such-command\nfull/b\tfirst\n@1\tsideways\nfull/c.up\ttext:\nfull/a.down\tnone\n\t\n")
        assertEquals(SwipeOrientation.FirstUp, s.orientation)
        assertEquals(setOf("full/a"), s.keys)
        assertEquals(Empty, s.resolve("full/a", up = false))
        assertEquals(SwipeSlots.Default, SwipeSlots.parse(""))
        // a line at its preset (a backup edited by hand) is none
        assertEquals(SwipeSlots.Default, SwipeSlots.parse("@1\tfirst-up\nfull/a.up\tfirst\nfull/a.down\tselect-all"))
    }

    // 0.6.3's 切输入法, 选输入法 back as written; a command of a later version drops its line alone, the slot at its preset
    @Test
    fun theInputMethodCommandsRoundTripAndALaterVersionsCommandIsSkipped() {
        val s = SwipeSlots.Default
            .with("full/q", up = true, Command(KeyCommand.SwitchInputMethod))
            .with("full/w", up = false, Command(KeyCommand.ChooseInputMethod))
        val text = s.serialize()
        assertTrue(text, "full/q.up\tswitch_input_method" in text && "full/w.down\tchoose_input_method" in text)
        assertEquals(s, SwipeSlots.parse(text))
        val later = SwipeSlots.parse(text + "\nfull/e.up\tsome_later_command\nfull/r.down\tcopy")
        assertEquals(Command(KeyCommand.SwitchInputMethod), later.resolve("full/q", up = true))
        assertEquals(SwipeSlots.Default.resolve("full/e", up = true), later.resolve("full/e", up = true))
        assertEquals(copy, later.resolve("full/r", up = false))
    }

    @Test
    fun aLongTextIsClipped() {
        val s = SwipeSlots.parse("full/a.up\ttext:" + "字".repeat(KeyShortcut.MAX_TEXT + 5))
        assertEquals(KeyShortcut.MAX_TEXT, (s.resolve("full/a", up = true) as Text).text.length)
    }

    @Test
    fun flippingSelectedKeysSwapsTheirOwnSlots() {
        val s = SwipeSlots.Default.with("full/q", up = false, Text("Q")).flipped(listOf("full/a", "full/q", space))
        assertEquals(selectAll, s.resolve("full/a", up = true))
        assertEquals(First, s.resolve("full/a", up = false))
        assertEquals(Text("Q"), s.resolve("full/q", up = true))
        assertEquals(First, s.resolve("full/q", up = false))
        assertEquals(Command(KeyCommand.EditMenu), s.resolve(space, up = false))
        assertEquals(Empty, s.resolve(space, up = true))
        assertEquals("others as they were", First, s.resolve("full/s", up = true))
        assertEquals("flipped twice is as it was", SwipeSlots.Default.with("full/q", up = false, Text("Q")), s.flipped(listOf("full/a", "full/q", space)))
    }

    @Test
    fun flippingAllSwapsEveryKeyTheOrientationToo() {
        val fns = listOf(space, backspace)
        val before = SwipeSlots.Default.with("full/q", up = false, Text("Q")).with("t9/5", up = true, copy)
        val s = before.flippedAll(fns)
        assertEquals(SwipeOrientation.FirstDown, s.orientation)
        assertEquals(selectAll, s.resolve("full/a", up = true))
        assertEquals(First, s.resolve("full/a", up = false))
        assertEquals(Text("Q"), s.resolve("full/q", up = true))
        assertEquals(copy, s.resolve("t9/5", up = false))
        assertEquals(Command(KeyCommand.EditMenu), s.resolve(space, up = false))
        assertEquals(Command(KeyCommand.Restore), s.resolve(backspace, up = true))
        assertEquals(Command(KeyCommand.Clear), s.resolve(backspace, up = false))
        assertEquals("flipped twice is as it was", before, s.flippedAll(fns))
    }

    @Test
    fun batchSetsAndResets() {
        val keys = listOf("full/a", "full/b")
        val empty = SwipeSlots.Default.withAll(keys, up = null, Empty)
        keys.forEach {
            assertEquals(Empty, empty.resolve(it, up = true))
            assertEquals(Empty, empty.resolve(it, up = false))
        }
        val downFirst = SwipeSlots.Default.withAll(keys, up = false, First)
        assertEquals(First, downFirst.resolve("full/a", up = false))
        assertEquals(First, downFirst.resolve("full/a", up = true))
        assertEquals(SwipeSlots.Default, empty.without(keys))
        assertEquals("a preset applied keeps nothing", SwipeSlots.Default.applied(SwipeOrientation.FirstDown), empty.applied(SwipeOrientation.FirstDown))
    }

    @Test
    fun functionKeysByName() {
        assertTrue(SwipeSlots.isFunction("fn/space"))
        assertFalse(SwipeSlots.isFunction("full/a"))
        assertEquals(KeyShortcut.Text("x"), Text("x").shortcut)
        assertEquals(KeyShortcut.None, First.shortcut)
    }

    @Test
    fun aMarkShowsTwoCharactersAsSeen() {
        assertEquals("你好", KeyMarkText.of("你好"))
        assertEquals("你好…", KeyMarkText.of("你好世界"))
        assertEquals("a", KeyMarkText.of("a"))
        assertEquals("🇨🇳🇯🇵…", KeyMarkText.of("🇨🇳🇯🇵🇺🇸"))
        assertEquals("a family and an accented letter, one each", "\uD83D\uDC68\u200D\uD83D\uDC69\u200D\uD83D\uDC67e\u0301…", KeyMarkText.of("\uD83D\uDC68\u200D\uD83D\uDC69\u200D\uD83D\uDC67e\u0301x"))
        assertEquals("a…", KeyMarkText.of("a\n  b c"))
        // nothing but spaces and breaks: signs of them, never a key that looks unset
        assertEquals("␣", KeyMarkText.of(" "))
        assertEquals("↵", KeyMarkText.of("\n"))
        assertEquals("a CRLF is one line break: one sign", "↵", KeyMarkText.of("\r\n"))
        assertEquals("⇥␣…", KeyMarkText.of("\t  "))
    }

    // where what [KeyMarkText.of] shows has no room on its key: its first character as seen and an ellipsis
    @Test
    fun aMarkShorterIsItsFirstCharacterAndAnEllipsis() {
        for ((text, shorter) in listOf(
            "现在怎么样了" to "现…",
            "你好" to "你…",
            "hi" to "h…",
            "好" to null,
            "🇨🇳🇯🇵🇺🇸" to "🇨🇳…",
            "\uD83D\uDC68\u200D\uD83D\uDC69\u200D\uD83D\uDC67e\u0301x" to "\uD83D\uDC68\u200D\uD83D\uDC69\u200D\uD83D\uDC67…",
            "a\n  b c" to null,
        )) assertEquals(text, shorter, KeyMarkText.shorter(text))
    }

    // the strokes are commands in format 1 still: an app before them drops that slot to its preset and keeps the rest
    @Test
    fun aStrokeIsStoredAsACommandInFormatOne() {
        val s = SwipeSlots.Default.with("t9/3", up = true, Command(KeyCommand.StrokePie)).with("t9/2", up = false, Command(KeyCommand.StrokeHeng))
        val text = s.serialize()
        assertEquals("@1\tfirst-up\nt9/3.up\tstroke_p\nt9/2.down\tstroke_h", text)
        assertEquals(s, SwipeSlots.parse(text))
        // as 0.6.0 reads it: a command key it does not know is skipped, the other line kept
        val before = SwipeSlots.parse(text.replace("stroke_p", "no-such-command"))
        assertEquals(First, before.resolve("t9/3", up = true))
        assertEquals(Command(KeyCommand.StrokeHeng), before.resolve("t9/2", up = false))
    }

    // a newer version's slots (a backup of it, a downgrade): its lines are not read, the presets stand
    @Test
    fun anotherVersionsSlotsAreThePresets() {
        assertEquals(SwipeSlots.Default, SwipeSlots.parse("@2\tfirst-down\nfull/a.up\tcopy"))
        assertEquals(SwipeSlots.Default, SwipeSlots.parse("@1\tfirst-down\n@2\nfull/a.up\tcopy"))
        assertEquals(SwipeOrientation.FirstDown, SwipeSlots.parse("@1\tfirst-down\nfull/a.up\tcopy").orientation)
    }

    @Test
    @Uat("TBL-68")
    fun theCommaAndTheFullStopTypeACharacter() {
        assertEquals(true, SwipeSlots.typesAChar("full/a"))
        assertEquals(true, SwipeSlots.typesAChar("zy9/3"))
        assertEquals(true, SwipeSlots.typesAChar("fn/comma"))
        assertEquals(true, SwipeSlots.typesAChar("fn/period"))
        assertEquals(false, SwipeSlots.typesAChar("fn/space"))
        assertEquals(false, SwipeSlots.typesAChar("fn/backspace"))
        // 笔画's keys as the nine keys' under them: its 3×3 types (分词 and 通配 too), its 0 not, as fn/zero
        assertEquals(true, SwipeSlots.typesAChar("stroke/7"))
        assertEquals(SwipeSlots.typesAChar("t9/7"), SwipeSlots.typesAChar("stroke/7"))
        assertEquals(false, SwipeSlots.typesAChar("stroke/0"))
        assertEquals(SwipeSlots.typesAChar("fn/zero"), SwipeSlots.typesAChar("stroke/0"))
    }

    // contract: the stored .look line, which 0.6.3 skips
    @Test
    @Uat("ST-239")
    fun aCommandDrawnAsTextIsStoredOnALineOfItsOwn() {
        val paste = Command(KeyCommand.Paste, asText = true)
        val s = SwipeSlots.Default.with("full/c", up = true, paste).with("fn/backspace", up = true, Command(KeyCommand.Clear, asText = true))
        val text = s.serialize()
        // the command's line as 0.6.3 writes it; the mark's line ends in neither .up nor .down, which 0.6.3 alone reads
        assertTrue(text, "full/c.up\tpaste\nfull/c.up.look\ttext" in text)
        assertTrue(text.lines().filter { it.substringBefore('\t').endsWith(".look") }.none { it.substringBefore('\t').endsWith(".up") || it.substringBefore('\t').endsWith(".down") })
        val read = SwipeSlots.parse(text)
        assertEquals(s, read)
        assertEquals(paste, read.resolve("full/c", up = true))
        assertTrue("a preset command drawn as text is a setting", read.isSet("fn/backspace", up = true))
        assertEquals(Command(KeyCommand.Clear, asText = true), read.resolve("fn/backspace", up = true))
        assertEquals("read without the mark's lines, the commands as they were", Command(KeyCommand.Paste),
            SwipeSlots.parse(text.lines().filterNot { it.contains(".look") }.joinToString("\n")).resolve("full/c", up = true))
    }

    @Test
    fun theMarkOfAnythingButACommandIsDropped() {
        val text = "@1\tfirst-up\nfull/q.up\ttext:你好\nfull/q.up.look\ttext\nfull/w.down.look\ttext\nfull/c.down.look\tbold"
        val read = SwipeSlots.parse(text)
        assertEquals(Text("你好"), read.resolve("full/q", up = true))
        assertFalse(read.isSet("full/w", up = false))
        assertEquals("an unknown mark: the preset as it was", copy, read.resolve("full/c", up = false))
        assertFalse(read.isSet("full/c"))
    }

    private fun flipsWithItsCommand(slot: Command) {
        val s = SwipeSlots.Default.with("full/c", up = false, slot)
        assertEquals(slot, s.flipped(listOf("full/c")).resolve("full/c", up = true))
        val all = s.flippedAll(emptyList())
        assertEquals(slot, all.resolve("full/c", up = true))
        assertEquals(all, SwipeSlots.parse(all.serialize()))
        assertTrue("a preset's command so drawn is a setting", s.isSet("full/c", up = false))
        assertEquals("unticked: back at the preset, drawn as an icon, no label kept", SwipeSlots.Default, s.with("full/c", up = false, copy))
        assertEquals("a preset chosen: every way an icon", SwipeSlots.Default, s.applied(SwipeOrientation.FirstUp))
    }

    @Test
    @Uat("ST-238", "ST-244")
    fun theMarkAndTheLabelGoWithTheirCommandWhenFlipped() = assertRows(
        "the mark goes with its command when flipped" to { flipsWithItsCommand(Command(KeyCommand.Copy, asText = true)) },
        "the label goes with its command" to { flipsWithItsCommand(Command(KeyCommand.Copy, asText = true, label = "拷")) },
    )

    private fun readSkipping(text: String, vararg lines: String) =
        SwipeSlots.parse(text.lines().filterNot { line -> lines.any { it in line } }.joinToString("\n"))

    // contract: the stored .label line, which 0.6.3 and a build knowing .look alone skip
    @Test
    @Uat("ST-244")
    fun aLabelIsALineOfItsOwnThatOlderBuildsSkip() = assertRows(
        "a command's own label is a line of its own that older builds skip" to {
            val paste = Command(KeyCommand.Paste, asText = true, label = "贴\t它\n\\")
            val text = SwipeSlots.Default.with("full/c", up = true, paste).serialize()
            assertTrue(text, "full/c.up\tpaste\nfull/c.up.look\ttext\nfull/c.up.label\t贴\\t它\\n\\\\" in text)
            assertEquals(paste, SwipeSlots.parse(text).resolve("full/c", up = true))
            assertEquals("a build knowing .look alone: drawn as the short name", Command(KeyCommand.Paste, asText = true),
                readSkipping(text, ".label").resolve("full/c", up = true))
            assertEquals("0.6.3: the command as it was", Command(KeyCommand.Paste), readSkipping(text, ".look", ".label").resolve("full/c", up = true))
            assertEquals("stored before labels: read as it was", Command(KeyCommand.Paste, asText = true),
                SwipeSlots.parse("@1\tfirst-up\nfull/c.up\tpaste\nfull/c.up.look\ttext").resolve("full/c", up = true))
        },
        "a text's label is a line of its own that older builds skip" to {
            val mail = Text("我的邮箱是 s@x.y", label = "邮箱")
            val s = SwipeSlots.Default.with("full/m", up = true, mail)
            val text = s.serialize()
            assertTrue(text, "full/m.up\ttext:我的邮箱是 s@x.y\nfull/m.up.label\t邮箱" in text)
            assertEquals(mail, SwipeSlots.parse(text).resolve("full/m", up = true))
            assertEquals("an older build: the text as it was", Text("我的邮箱是 s@x.y"), readSkipping(text, ".label").resolve("full/m", up = true))
            assertEquals("the label goes with its text", mail, s.flipped(listOf("full/m")).resolve("full/m", up = false))
        },
    )

    @Test
    fun aLabelOfACommandNotAsTextOrOfNeitherOrBlankIsDropped() {
        val text = "@1\tfirst-up\nfull/q.up\ttext:你好\nfull/q.up.label\t好\nfull/c.up\tpaste\nfull/c.up.label\t贴\n" +
            "full/v.up\tcopy\nfull/v.up.look\ttext\nfull/v.up.label\t  \nfull/x.down.label\t剪\nfull/z.up\tnone\nfull/z.up.label\t空"
        val read = SwipeSlots.parse(text)
        assertEquals(Text("你好", label = "好"), read.resolve("full/q", up = true))
        assertEquals(Empty, read.resolve("full/z", up = true))
        assertEquals(Command(KeyCommand.Paste), read.resolve("full/c", up = true))
        assertEquals(Command(KeyCommand.Copy, asText = true), read.resolve("full/v", up = true))
        assertFalse(read.isSet("full/x"))
        val long = "长".repeat(KeyShortcut.MAX_TEXT + 5)
        assertEquals(KeyShortcut.MAX_TEXT, SwipeSlot.labelOf(long)?.length)
        assertEquals(null, SwipeSlot.labelOf(" \n "))
    }

    @Test
    fun leftAndRightAreEmptyTillSetAndTheirOwnLines() {
        val a = "full/a"
        assertEquals(Empty, SwipeSlots.Default.resolve(a, SwipeWay.Left))
        val s = SwipeSlots.Default.with(a, SwipeWay.Right, Text("x")).with(a, SwipeWay.Left, copy)
        assertEquals("@1\tfirst-up\nfull/a.right\ttext:x\nfull/a.left\tcopy", s.serialize())
        assertEquals(s, SwipeSlots.parse(s.serialize()))
        assertTrue(s.isSet(a))
        assertFalse(s.isSet(a, up = true))
        assertEquals("their preset, none, not kept", SwipeSlots.Default, s.with(a, SwipeWay.Right, Empty).with(a, SwipeWay.Left, Empty))
    }

    @Test
    fun flippingLeavesLeftAndRight() {
        val s = SwipeSlots.Default.with("full/a", SwipeWay.Left, copy).with("full/a", true, Text("u"))
        val all = s.flippedAll(emptyList())
        assertEquals(copy, all.resolve("full/a", SwipeWay.Left))
        assertEquals(Text("u"), all.resolve("full/a", up = false))
        assertEquals(copy, s.flipped(listOf("full/a")).resolve("full/a", SwipeWay.Left))
    }

    @Test
    fun aFunctionKeyHasNoLeftNorRight() {
        val read = SwipeSlots.parse("@1\tfirst-up\nfn/space.left\tcopy")
        assertEquals("a backup's line read, never reached", Empty, read.resolve(space, SwipeWay.Left))
        assertEquals("nor written back", SwipeSlots.Default, read)
        val all = SwipeSlots.Default.withAll(listOf(space, "full/a"), null as SwipeWay?, Text("x"))
        assertFalse(all.isSet(space, SwipeWay.Left))
        assertTrue(all.isSet(space, up = true))
        assertTrue(SwipeWay.entries.all { all.isSet("full/a", it) })
        assertEquals("恢复默认 all four", SwipeSlots.Default, all.without(listOf(space, "full/a")))
    }

    @Test
    fun everyCommandIsReadBackAsStored() {
        for (command in KeyCommand.entries) {
            val stored = "@1\tfirst-up\nfull/q.up\t${command.key}\nfull/q.up.look\ttext\nfull/w.down\t${command.key}"
            assertEquals(SwipeSlot.Command(command, asText = true), SwipeSlots.parse(stored).resolve("full/q", up = true))
            assertEquals(stored, SwipeSlots.parse(stored).serialize())
        }
    }

    // as the board crate's
    @Test
    fun aLaterVersionsCommandIsKeptTillItsWayIsSet() {
        val stored = "@1\tfirst-up\nfull/a.up\tnext_thing\nfull/a.up.look\ttext\nfull/a.up.label\t新\nfull/b.left\tthing2"
        val slots = SwipeSlots.parse(stored)
        assertEquals(SwipeSlot.First, slots.resolve("full/a", up = true))
        assertEquals(stored, slots.serialize())
        assertEquals(stored.replace("first-up\n", "first-up\nfull/c.up\tnone\n"), slots.with("full/c", up = true, SwipeSlot.Empty).serialize())
        assertEquals("@1\tfirst-up\nfull/b.left\tthing2", slots.with("full/a", up = true, SwipeSlot.First).serialize())
        assertEquals("@1\tfirst-up", slots.without(listOf("full/a", "full/b")).serialize())
        assertTrue("\nfull/a.down\tnext_thing" in slots.flippedAll(emptyList()).serialize())
    }

    // 翻转 and 翻转上下滑, a letter and a function key: the other way has it, and back again
    @Uat("KB-393")
    @Test
    fun aLaterVersionsCommandGoesWithItsSlotWhenFlipped() {
        val flips = { key: String ->
            listOf<Pair<String, (SwipeSlots) -> SwipeSlots>>(
                "翻转" to { it.flipped(listOf(key)) }, "翻转上下滑" to { it.flippedAll(emptyList()) }, "翻转上下滑, the key listed" to { it.flippedAll(listOf(space)) },
            )
        }
        val rows = listOf("full/a", space).flatMap { key -> flips(key).map { (how, flip) -> Triple(key, how, flip) } }
        assertRows(rows, { (key, how) -> "$key $how" }) { (key, _, flip) ->
            val slots = SwipeSlots.parse("@1\tfirst-up\n$key.up\tnext_thing\n$key.up.look\ttext\n$key.up.label\t新\n$key.down\tcopy\nfull/b.left\tthing2")
            val once = flip(slots).serialize()
            for (line in listOf("$key.down\tnext_thing", "$key.down.look\ttext", "$key.down.label\t新", "$key.up\tcopy", "full/b.left\tthing2")) {
                assertTrue("$line in $once", line in once.lines())
            }
            assertEquals(once, copy, SwipeSlots.parse(once).resolve(key, up = true))
            assertEquals("twice", slots, flip(flip(slots)))
        }
    }
}
