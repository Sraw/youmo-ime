/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.rs.RustKeyPage.Stored
import org.fcitx.fcitx5.android.input.keys.First as KeyFirst
import org.fcitx.fcitx5.android.input.keys.ItemMark
import org.fcitx.fcitx5.android.input.keys.KeyEdit
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.input.keys.ScrollListStore
import org.fcitx.fcitx5.android.input.keys.UserList
import org.fcitx.fcitx5.android.input.pet.PetActionStore
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.SwipeOrientation
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot.Command
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot.Empty
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot.First
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot.Text
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.input.shortcut.SwipeWay
import org.fcitx.fcitx5.android.scene.keys.DefaultList
import org.fcitx.fcitx5.android.scene.keys.Item
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.fcitx.fcitx5.android.scene.keys.ScrollDefaults
import org.fcitx.fcitx5.android.scene.rules.KeyMarks.At
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** The page's rules have their cases in `swipe_editor`'s tests: here what crosses, and what each action makes of the slots. */
class RustKeyPageTest {

    private val space = "fn/space"
    private val backspace = "fn/backspace"
    private val copy = Command(KeyCommand.Copy)
    private val selectAll = Command(KeyCommand.SelectAll)
    private val now = Stored("@1\tfirst-up", KeyLists.HEADER, up = true, down = false, At.TopRight, At.TopLeft, "", "")

    private fun SwipeSlots.after(act: (Stored) -> RustKeyPage.Outcome?): SwipeSlots = SwipeSlots.parse(act(now.copy(swipes = serialize()))!!.stored.swipes)

    private fun SwipeSlots.flipped(keys: List<String>) = after { RustKeyPage.flip(it, keys) }

    private fun SwipeSlots.flippedAll() = after(RustKeyPage::flipAll)

    @Test
    fun aPresetAndAFlipOfAllSwapThePlacesTheFlipTheSwitchesToo() {
        val down = RustKeyPage.preset(now, SwipeOrientation.FirstDown)!!
        assertFalse(down.tooLong)
        assertEquals(now.copy(swipes = "@1\tfirst-down", upAt = At.TopLeft, downAt = At.TopRight), down.stored)
        val flipped = RustKeyPage.flipAll(now)!!.stored
        assertEquals(listOf(false, true, At.TopLeft, At.TopRight), listOf(flipped.up, flipped.down, flipped.upAt, flipped.downAt))
        assertEquals(now, RustKeyPage.flipAll(flipped)!!.stored)
        val later = now.copy(swipes = "@2\tfirst-up")
        assertEquals("a later version's is left", later, RustKeyPage.flipAll(later)!!.stored)
    }

    @Test
    fun aKeysOkSetsItsWaysAndItsLongPress() {
        val id = KeyId("full/a")
        val default = DefaultList(listOf(Item("a"), Item("A")), listOf(Item("@")), Item("@"))
        val start = KeyEdit(listOf("a", "A", "@"), "@", null)
        val chosen = mapOf(SwipeWay.Up to First, SwipeWay.Down to Text("x\ty", label = "z"), SwipeWay.Left to copy)
        val editor = RustListEditor.menu(id, start, default)
        fun saved() = editor.save(now, "full/a", chosen, id, start, default)!!.stored
        assertEquals("@1\tfirst-up\nfull/a.down\ttext:x\\ty\nfull/a.down.label\tz\nfull/a.left\tcopy".lines().toSet(), saved().swipes.lines().toSet())
        assertEquals("the long press untouched", KeyLists.HEADER, saved().lists)
        editor.add("好")
        editor.makeFirst()
        val list = KeyLists.parse(saved().lists)!![id]
        assertEquals(UserList(false, listOf("a", "A", "@", "好"), KeyFirst.Literal("好")), list)
        assertEquals("a key of none", now.lists, RustKeyPage.save(now, "full/a", chosen)!!.stored.lists)
        assertEquals("both put back", now, RustKeyPage.resetKey(saved(), "full/a", id)!!.stored)
        assertEquals("the swipes alone", saved().lists, RustKeyPage.resetKey(saved(), "full/a", null)!!.stored.lists)
    }

    // back at what the key has by default, its list goes; a mark alone is a change
    @Test
    fun aListBackAtItsDefaultIsNotKept() {
        val id = KeyId("full/a")
        val default = DefaultList(listOf(Item("a")), listOf(Item("@")), Item("a"))
        val user = UserList(false, listOf("a", "@", "\$year"), marks = mapOf("\$year" to ItemMark.Variables))
        val stored = now.copy(lists = KeyLists.Empty.with(id, user, null).serialize())
        val start = KeyEdit(user.items, "a", user)
        val editor = RustListEditor.menu(id, start, default)
        fun lists() = editor.save(stored, "full/a", emptyMap(), id, start, default)!!.stored.lists
        assertEquals("as it started", stored.lists, lists())
        editor.tap(2)
        editor.toggle(ItemMark.Variables)
        assertEquals(emptyMap<String, ItemMark>(), KeyLists.parse(lists())!![id]!!.marks)
        editor.delete()
        assertNull(KeyLists.parse(lists())!![id])
    }

    @Test
    fun aStepIsTakenBackWhereNothingChangedSince() {
        val after = RustKeyPage.flipAll(now)!!.stored
        assertEquals(now, RustKeyPage.undone(now, after, cards = false, after))
        assertNull(RustKeyPage.undone(now, after, cards = false, after.copy(down = false)))
        val scrolled = after.copy(scroll = "@1", pet = "@1\ntap\tcopy")
        assertEquals("the cards as they are now", now.copy(scroll = scrolled.scroll, pet = scrolled.pet), RustKeyPage.undone(now, after, cards = false, scrolled))
        assertNull(RustKeyPage.undone(now, after, cards = true, scrolled))
    }

    @Test
    fun resetAllLeavesTheSwipesAndALaterVersionsStores() {
        val set = now.copy(
            swipes = "@1\tfirst-up\nfull/a.up\tnone", lists = KeyLists.Empty.with(KeyId("full/a"), UserList(true), null).serialize(),
            pet = RustPetActions.Empty.with(PetActionStore.Gesture.TAP, KeyCommand.Copy).serialize(),
        )
        val reset = RustKeyPage.resetAll(set).stored
        assertEquals(set.swipes, reset.swipes)
        assertEquals(KeyLists.Empty, KeyLists.parse(reset.lists))
        assertTrue(RustPetActions.parse(reset.pet).isEmpty)
        val later = now.copy(lists = "@9\nfull/h\tset\t*\th", scroll = "@9\nx", pet = "@9\ntap\tselect_all\nhold\tcopy")
        assertEquals(later, RustKeyPage.resetAll(later).stored)
    }

    @Test
    fun aChangePastWhatABackupRestoresIsRefused() {
        val long = Text("长".repeat(200))
        val keys = listOf("full", "luan17", "own").flatMap { b -> ('a'..'z').map { "$b/$it" } }
        val full = now.copy(swipes = keys.fold(SwipeSlots.Default) { s, key -> SwipeWay.entries.fold(s) { t, way -> t.with(key, way, long) } }.serialize())
        assertTrue(full.swipes.toByteArray().size > 131_072)
        val grown = RustKeyPage.save(full, "t9/2", mapOf(SwipeWay.Up to long))!!
        assertTrue(grown.tooLong)
        assertEquals("nothing changed", full, grown.stored)
        assertFalse("one that shrinks it is kept", RustKeyPage.setEmpty(full, listOf("full/a"), SwipeWay.Up)!!.tooLong)
    }

    @Test
    fun withoutTheLibraryOnlyTheScrollListsAreReset() {
        TouchLibrary.answerInTests = { false }
        try {
            assertNull(RustKeyPage.flipAll(now))
            val set = now.copy(scroll = "@1\nnumber\tt|#", pet = "@1\ntap\tcopy")
            val reset = RustKeyPage.resetAll(set).stored
            assertTrue(ScrollListStore.parse(set.scroll).isSet(ScrollDefaults.NUMBER))
            assertEquals(set.copy(scroll = ScrollListStore.Empty.serialize()), reset)
            assertEquals(set, RustKeyPage.undone(set, reset, cards = true, reset))
            assertNull(RustKeyPage.undone(set, reset, cards = true, set))
            val later = now.copy(scroll = "@9\nx")
            assertEquals(later, RustKeyPage.resetAll(later).stored)
        } finally {
            TouchLibrary.answerInTests = null
        }
    }

    @Test
    fun aPanicChangesNothing() {
        TouchLibrary.answerInTests = { error("a test's panic") }
        try {
            assertNull(RustKeyPage.flipAll(now))
            assertNull(RustKeyPage.save(now, "full/q", mapOf(SwipeWay.Up to SwipeSlot.Empty)))
            assertEquals(now, RustKeyPage.undone(now, now, cards = false, now))
        } finally {
            TouchLibrary.answerInTests = null
        }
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
        val before = SwipeSlots.Default.with("full/q", up = false, Text("Q")).with("t9/5", up = true, copy)
        val s = before.flippedAll()
        assertEquals(SwipeOrientation.FirstDown, s.orientation)
        assertEquals(selectAll, s.resolve("full/a", up = true))
        assertEquals(First, s.resolve("full/a", up = false))
        assertEquals(Text("Q"), s.resolve("full/q", up = true))
        assertEquals(copy, s.resolve("t9/5", up = false))
        assertEquals(Command(KeyCommand.EditMenu), s.resolve(space, up = false))
        assertEquals(Command(KeyCommand.Restore), s.resolve(backspace, up = true))
        assertEquals(Command(KeyCommand.Clear), s.resolve(backspace, up = false))
        assertEquals("flipped twice is as it was", before, s.flippedAll())
    }

    @Test
    fun batchSetsAndResets() {
        val keys = listOf("full/a", "full/b")
        val empty = SwipeSlots.Default.after { RustKeyPage.setEmpty(it, keys, null) }
        keys.forEach {
            assertEquals(Empty, empty.resolve(it, up = true))
            assertEquals(Empty, empty.resolve(it, up = false))
        }
        val downFirst = SwipeSlots.Default.after { RustKeyPage.setFirst(it, keys, SwipeWay.Down) }
        assertEquals(First, downFirst.resolve("full/a", up = false))
        assertEquals(First, downFirst.resolve("full/a", up = true))
        assertEquals(SwipeSlots.Default, empty.after { RustKeyPage.resetKeys(it, keys) })
        assertEquals("a preset applied keeps nothing", SwipeSlots.parse("@1\tfirst-down"), empty.after { RustKeyPage.preset(it, SwipeOrientation.FirstDown) })
    }

    private fun flipsWithItsCommand(slot: Command) {
        val s = SwipeSlots.Default.with("full/c", up = false, slot)
        assertEquals(slot, s.flipped(listOf("full/c")).resolve("full/c", up = true))
        val all = s.flippedAll()
        assertEquals(slot, all.resolve("full/c", up = true))
        assertEquals(all, SwipeSlots.parse(all.serialize()))
        assertTrue("a preset's command so drawn is a setting", s.isSet("full/c", up = false))
        assertEquals("unticked: back at the preset, drawn as an icon, no label kept", SwipeSlots.Default, s.with("full/c", up = false, copy))
        assertEquals("a preset chosen: every way an icon", SwipeSlots.Default, s.after { RustKeyPage.preset(it, SwipeOrientation.FirstUp) })
    }

    @Test
    @Uat("ST-238", "ST-244")
    fun theMarkAndTheLabelGoWithTheirCommandWhenFlipped() = assertRows(
        "the mark goes with its command when flipped" to { flipsWithItsCommand(Command(KeyCommand.Copy, asText = true)) },
        "the label goes with its command" to { flipsWithItsCommand(Command(KeyCommand.Copy, asText = true, label = "拷")) },
    )

    @Test
    @Uat("ST-244")
    fun aTextsLabelGoesWithItWhenFlipped() {
        val mail = Text("我的邮箱是 s@x.y", label = "邮箱")
        val s = SwipeSlots.Default.with("full/m", up = true, mail)
        assertEquals(mail, s.flipped(listOf("full/m")).resolve("full/m", up = false))
    }

    @Test
    fun flippingLeavesLeftAndRight() {
        val s = SwipeSlots.Default.with("full/a", SwipeWay.Left, copy).with("full/a", true, Text("u"))
        val all = s.flippedAll()
        assertEquals(copy, all.resolve("full/a", SwipeWay.Left))
        assertEquals(Text("u"), all.resolve("full/a", up = false))
        assertEquals(copy, s.flipped(listOf("full/a")).resolve("full/a", SwipeWay.Left))
    }

    // 翻转 and 翻转上下滑, a letter and a function key: the other way has it, and back again
    @Uat("KB-393")
    @Test
    fun aLaterVersionsCommandGoesWithItsSlotWhenFlipped() {
        val flips = { key: String ->
            listOf<Pair<String, (SwipeSlots) -> SwipeSlots>>(
                "翻转" to { it.flipped(listOf(key)) }, "翻转上下滑" to { it.flippedAll() },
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
