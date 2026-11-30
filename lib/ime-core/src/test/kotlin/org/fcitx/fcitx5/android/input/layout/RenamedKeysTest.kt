/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.layout

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.input.keys.First
import org.fcitx.fcitx5.android.input.keys.ItemMark
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.input.keys.UserList
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

// a theme pack's keys renamed as its layout is made the user's: the settings copied, the old kept
class RenamedKeysTest {
    private val renames = mapOf("fn/mine" to "t1234abcd-k18/r1c1", "g18/nope" to "t1234abcd-k18/r1c3")

    @Test
    fun aListIsCopiedWholeItsMarksWithItAndTheOldKept() {
        val marked = UserList(false, listOf("\$year", "a"), First.Literal("a"), mapOf("\$year" to ItemMark.Variables))
        val text = KeyLists.of(mapOf(KeyId("fn/mine") to marked, KeyId("g18/q") to UserList.Off)).serialize()
        val out = KeyLists.parse(RenamedKeys.keyLists(text, renames))!!
        assertEquals(marked, out[KeyId("t1234abcd-k18/r1c1")])
        assertEquals(marked, out[KeyId("fn/mine")])
        assertEquals(UserList.Off, out[KeyId("g18/q")])
        // nothing of g18/nope set: nothing under its new name
        assertNull(out[KeyId("t1234abcd-k18/r1c3")])
        assertEquals(3, out.lists.size)
    }

    @Test
    @Uat("ST-193")
    fun aLongPressTurnedOffIsCopiedOff() {
        // copied through `with` and no default, an off list was taken for no setting and dropped
        val text = KeyLists.of(mapOf(KeyId("fn/mine") to UserList.Off)).serialize()
        val out = KeyLists.parse(RenamedKeys.keyLists(text, renames))!!
        assertEquals(UserList.Off, out[KeyId("t1234abcd-k18/r1c1")])
        assertEquals(UserList.Off, out[KeyId("fn/mine")])
    }

    @Test
    fun aListTheNewNameHasIsTheUsersAndKept() {
        val mine = UserList(false, listOf("x"))
        val text = KeyLists.of(mapOf(KeyId("fn/mine") to UserList.Off, KeyId("t1234abcd-k18/r1c1") to mine)).serialize()
        assertNull(RenamedKeys.keyLists(text, renames))
    }

    @Test
    fun listsNotReadAsTheyAreAreLeft() {
        assertNull(RenamedKeys.keyLists(null, renames))
        assertNull(RenamedKeys.keyLists("", renames))
        // @1's, migrated elsewhere first; a later version's
        assertNull(RenamedKeys.keyLists("@1\nfn/mine\toff", renames))
        assertNull(RenamedKeys.keyLists("@9\nfn/mine\toff", renames))
        // nothing renamed set: unchanged
        assertNull(RenamedKeys.keyLists(KeyLists.of(mapOf(KeyId("g18/q") to UserList.Off)).serialize(), renames))
    }

    @Test
    @Uat("ST-193")
    fun swipesAreCopiedEachWayApart() {
        val up = SwipeSlot.Text("hi")
        val text = SwipeSlots.Default.with("fn/mine", true, up).with("g18/nope", false, SwipeSlot.Empty).serialize()
        val out = SwipeSlots.parse(RenamedKeys.keySwipes(text, renames)!!)
        assertEquals(up, out.resolve("t1234abcd-k18/r1c1", true))
        assertEquals(false, out.isSet("t1234abcd-k18/r1c1", false))
        assertEquals(SwipeSlot.Empty, out.resolve("t1234abcd-k18/r1c3", false))
        assertEquals(up, out.resolve("fn/mine", true))
        // one the new name has: the user's
        val own = SwipeSlots.Default.with("fn/mine", true, up).with("t1234abcd-k18/r1c1", true, SwipeSlot.Text("mine"))
        assertNull(RenamedKeys.keySwipes(own.serialize(), renames))
        // none set, or none: nothing
        assertNull(RenamedKeys.keySwipes("", renames))
        assertNull(RenamedKeys.keySwipes(null, renames))
    }

    // 乱序17's keys their own: what the user set on the full keyboard's copied once, a mark against a second time
    @Test
    @Uat("KB-143")
    fun luan17sKeysTakeTheFullKeyboardsSettingsOnceAsTheyAre() {
        val h = UserList(false, listOf("h", "H"), First.Literal("H"))
        val noU = UserList(false, listOf("+", "D"))
        val own = UserList(false, listOf("j"))
        val lists = KeyLists.of(mapOf(KeyId("full/h") to h, KeyId("full/d") to noU, KeyId("full/j") to UserList.Off, KeyId("luan17/j") to own)).serialize()
        val swipes = SwipeSlots.Default.with("full/h", true, SwipeSlot.Text("hp")).with("full/s", false, SwipeSlot.Empty).serialize()
        val (l, s) = RenamedKeys.luan17(lists, swipes)
        val outLists = KeyLists.parse(l)!!
        assertEquals(h, outLists[KeyId("luan17/h")])
        assertEquals(h, outLists[KeyId("full/h")])
        // as it was: no U is added to a D the user set
        assertEquals(noU, outLists[KeyId("luan17/d")])
        // never over 乱序17's own
        assertEquals(own, outLists[KeyId("luan17/j")])
        assertEquals(setOf(RenamedKeys.LUAN17_COPIED), outLists.copied)
        val outSwipes = SwipeSlots.parse(s!!)
        assertEquals(SwipeSlot.Text("hp"), outSwipes.resolve("luan17/h", true))
        assertEquals(SwipeSlot.Empty, outSwipes.resolve("luan17/s", false))
        assertEquals(setOf(RenamedKeys.LUAN17_COPIED), outSwipes.copied)
        // once: a full/h set afterwards stays the full keyboard's
        val later = KeyLists.parse(l)!!.with(KeyId("full/q"), UserList(false, listOf("q")), null).serialize()
        assertEquals(null to null, RenamedKeys.luan17(later, s))
    }

    @Test
    fun aNewInstallIsMarkedSoTheFullKeyboardsLaterSettingsAreNotCopied() {
        val (l, s) = RenamedKeys.luan17(KeyLists.HEADER, null)
        assertEquals(setOf(RenamedKeys.LUAN17_COPIED), KeyLists.parse(l)!!.copied)
        assertEquals(setOf(RenamedKeys.LUAN17_COPIED), SwipeSlots.parse(s!!).copied)
        // a later version's left as it is
        assertEquals(null to null, RenamedKeys.luan17("@4\nfull/h\tset\t*\th", "@2\tx"))
    }

    // 笔画's 3×3 its own: the nine keys' settings of the same places copied once, never over 笔画's, beside 乱序17's mark
    @Test
    @Uat("TBL-70")
    fun strokesKeysTakeTheNineKeysSettingsOnce() {
        val two = UserList(false, listOf("a", "2"), First.Literal("2"))
        val own = UserList(false, listOf("x"))
        val lists = KeyLists.of(mapOf(KeyId("t9/2") to two, KeyId("t9/5") to UserList.Off, KeyId("t9/3") to UserList(false, listOf("d")), KeyId("stroke/3") to own))
            .copied(RenamedKeys.LUAN17_COPIED).serialize()
        val swipes = SwipeSlots.Default.with("t9/2", true, SwipeSlot.Text("hi")).with("t9/9", false, SwipeSlot.Empty).with("fn/zero", true, SwipeSlot.Empty).serialize()
        val (l, s) = RenamedKeys.stroke(lists, swipes)
        val outLists = KeyLists.parse(l)!!
        assertEquals(KeyLists.parse(lists)!![KeyId("t9/2")]!!, outLists[KeyId("stroke/2")])
        assertEquals(outLists[KeyId("stroke/2")], outLists[KeyId("t9/2")])
        assertEquals(UserList.Off, outLists[KeyId("stroke/5")])
        assertEquals(own, outLists[KeyId("stroke/3")])
        assertEquals(setOf(RenamedKeys.LUAN17_COPIED, RenamedKeys.STROKE_COPIED), outLists.copied)
        val outSwipes = SwipeSlots.parse(s!!)
        assertEquals(SwipeSlot.Text("hi"), outSwipes.resolve("stroke/2", true))
        assertEquals(SwipeSlot.Empty, outSwipes.resolve("stroke/9", false))
        assertEquals(false, outSwipes.isSet("stroke/1", true))
        assertEquals(setOf(RenamedKeys.STROKE_COPIED), outSwipes.copied)
        // once: a nine key set afterwards stays the nine keys'; a new install marked with nothing to copy
        val later = outLists.with(KeyId("t9/7"), UserList(false, listOf("q")), null).serialize()
        assertEquals(null to null, RenamedKeys.stroke(later, s))
        assertNull(KeyLists.parse(later)!![KeyId("stroke/7")])
        val (n, ns) = RenamedKeys.stroke(KeyLists.HEADER, null)
        assertEquals(setOf(RenamedKeys.STROKE_COPIED), KeyLists.parse(n)!!.copied)
        assertEquals(setOf(RenamedKeys.STROKE_COPIED), SwipeSlots.parse(ns!!).copied)
    }

    // 笔画's 0 by the nine keys' 0, under its own mark: a list marked [STROKE_COPIED] already (a 0.7.0 test build's) still gets it, its 3×3 untouched
    @Test
    @Uat("TBL-70")
    fun strokesZeroTakesTheNineKeysZeroOnceEvenAfterThe3x3() {
        val lists = KeyLists.of(mapOf(KeyId("t9/2") to UserList.Off)).copied(RenamedKeys.STROKE_COPIED).serialize()
        val swipes = SwipeSlots.Default.with("fn/zero", true, SwipeSlot.Text("hi")).with("t9/2", false, SwipeSlot.Empty)
            .copied(RenamedKeys.STROKE_COPIED).serialize()
        val (l, s) = RenamedKeys.strokeZero(lists, swipes)
        val outLists = KeyLists.parse(l)!!
        assertNull(outLists[KeyId("stroke/2")])
        assertEquals(setOf(RenamedKeys.STROKE_COPIED, RenamedKeys.STROKE_ZERO_COPIED), outLists.copied)
        val outSwipes = SwipeSlots.parse(s!!)
        assertEquals(SwipeSlot.Text("hi"), outSwipes.resolve("stroke/0", true))
        assertEquals(false, outSwipes.isSet("stroke/2", false))
        // once, never over 笔画's own
        assertEquals(null to null, RenamedKeys.strokeZero(l, s))
        val own = SwipeSlots.Default.with("fn/zero", true, SwipeSlot.Text("hi")).with("stroke/0", true, SwipeSlot.Text("mine")).serialize()
        assertEquals(SwipeSlot.Text("mine"), SwipeSlots.parse(RenamedKeys.strokeZero(null, own).second!!).resolve("stroke/0", true))
    }

    @Test
    fun theMarkOutlivesEveryChangeAndARenamedPack() {
        val marked = KeyLists.parse(KeyLists.Empty.copied("luan17").serialize())!!
        assertEquals(setOf("luan17"), marked.copied)
        assertEquals(setOf("luan17"), marked.with(KeyId("full/a"), UserList(false, listOf("x")), null).without(listOf(KeyId("full/a"))).cleared().copied)
        val renamed = RenamedKeys.keyLists(marked.with(KeyId("fn/mine"), UserList(false, listOf("x")), null).serialize(), renames)
        assertEquals(setOf("luan17"), KeyLists.parse(renamed)!!.copied)
        val slots = SwipeSlots.parse(SwipeSlots.Default.copied("luan17").serialize())
        assertEquals(setOf("luan17"), slots.with("fn/mine", true, SwipeSlot.Empty).without(listOf("fn/mine")).flippedAll(emptyList()).applied(slots.orientation).copied)
        val renamedSlots = RenamedKeys.keySwipes(slots.with("full/q", true, SwipeSlot.Text("x")).serialize(), mapOf("full/q" to "t1234abcd-k18/r1c1"))
        assertEquals(setOf("luan17"), SwipeSlots.parse(renamedSlots!!).copied)
    }
}
