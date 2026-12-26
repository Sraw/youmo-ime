/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.layout

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.assertRows
import org.fcitx.fcitx5.android.engine.rs.RustKeySettings
import org.fcitx.fcitx5.android.engine.rs.RustKeySettings.KeyCopy
import org.fcitx.fcitx5.android.input.keys.First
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

    private fun lists(vararg of: Pair<String, UserList>) = of.fold(KeyLists.Empty) { l, (key, list) -> l.plus(KeyId(key), list) }

    private fun items(vararg of: String) = UserList(false, of.toList())

    @Test
    @Uat("ST-193")
    fun aListIsCopiedAsItIsAndNeverOverTheUsers() {
        val out = KeyLists.parse(RustKeySettings.renamedLists(lists("fn/mine" to UserList.Off, "g18/q" to items("q")).serialize(), renames))!!
        assertEquals("one turned off is copied off", UserList.Off, out[KeyId("t1234abcd-k18/r1c1")])
        assertEquals(UserList.Off, out[KeyId("fn/mine")])
        assertEquals("nothing of g18/nope set", 3, out.lists.size)
        assertNull(RustKeySettings.renamedLists(lists("fn/mine" to UserList.Off, "t1234abcd-k18/r1c1" to items("x")).serialize(), renames))
        assertNull(RustKeySettings.renamedLists(null, renames))
        assertNull("a later version's", RustKeySettings.renamedLists("@9\nfn/mine\toff", renames))
    }

    // each copy: what the user set on the old key under the new one once, as it was, and never over the new one's own
    @Test
    @Uat("KB-143", "TBL-70")
    fun theOneTimeCopiesKeepTheUsersOwnAndAreMadeOnce() {
        val first = UserList(false, listOf("h", "H"), First.Literal("H"))
        val rows = listOf(
            Triple("luan17", KeyCopy.LUAN17, listOf("full/h" to "luan17/h", "full/j" to "luan17/j", "full/s" to "luan17/s")),
            Triple("stroke", KeyCopy.STROKE, listOf("t9/2" to "stroke/2", "t9/3" to "stroke/3", "t9/9" to "stroke/9")),
        )
        assertRows(rows, { it.first }) { (mark, copy, keys) ->
            val (copied, owned, off) = keys
            val (l, s) = RustKeySettings.copied(
                copy,
                lists(copied.first to first, owned.first to items("theirs"), owned.second to items("mine"), off.first to UserList.Off).copied("other").serialize(),
                SwipeSlots.Default.with(copied.first, true, SwipeSlot.Text("hp")).with(owned.first, true, SwipeSlot.Text("theirs"))
                    .with(owned.second, true, SwipeSlot.Text("mine")).with(off.first, false, SwipeSlot.Empty).serialize(),
            )
            val list = KeyLists.parse(l)!!
            assertEquals(mark, listOf(first, items("mine"), UserList.Off), keys.map { list[KeyId(it.second)] })
            assertEquals("$mark: the old ones stay", listOf(first, items("theirs"), UserList.Off), keys.map { list[KeyId(it.first)] })
            assertEquals(setOf("other", mark), list.copied)
            val slots = SwipeSlots.parse(s!!)
            assertEquals(mark, listOf(SwipeSlot.Text("hp"), SwipeSlot.Text("mine")), listOf(copied, owned).map { slots.resolve(it.second, true) })
            assertEquals(mark, SwipeSlot.Empty, slots.resolve(off.second, false))
            assertEquals(false, slots.isSet(copied.second, false))
            // set on the old key afterwards: the old key's alone
            assertEquals(mark, null to null, RustKeySettings.copied(copy, list.without(listOf(KeyId(off.second))).serialize(), s))
        }
    }

    // 笔画's 0 under its own mark: lists marked `stroke` already still get it, their 3×3 untouched
    @Test
    @Uat("TBL-70")
    fun strokesZeroTakesTheNineKeysZeroOnceEvenAfterThe3x3() {
        val marked = lists("t9/2" to UserList.Off, "fn/zero" to items("〇")).copied("stroke").serialize()
        val swipes = SwipeSlots.Default.with("fn/zero", true, SwipeSlot.Text("hi")).with("t9/2", false, SwipeSlot.Empty).copied("stroke").serialize()
        val (l, s) = RustKeySettings.copied(KeyCopy.STROKE_ZERO, marked, swipes)
        val out = KeyLists.parse(l)!!
        assertEquals(listOf(items("〇"), null), listOf("stroke/0", "stroke/2").map { out[KeyId(it)] })
        assertEquals(setOf("stroke", "stroke0"), out.copied)
        val slots = SwipeSlots.parse(s!!)
        assertEquals(SwipeSlot.Text("hi"), slots.resolve("stroke/0", true))
        assertEquals(false, slots.isSet("stroke/2", false))
        assertEquals(null to null, RustKeySettings.copied(KeyCopy.STROKE_ZERO, l, s))
        val own = RustKeySettings.copied(
            KeyCopy.STROKE_ZERO,
            lists("fn/zero" to items("〇"), "stroke/0" to items("mine")).serialize(),
            SwipeSlots.Default.with("fn/zero", true, SwipeSlot.Text("hi")).with("stroke/0", true, SwipeSlot.Text("mine")).serialize(),
        )
        assertEquals(items("mine"), KeyLists.parse(own.first)!![KeyId("stroke/0")])
        assertEquals(SwipeSlot.Text("mine"), SwipeSlots.parse(own.second!!).resolve("stroke/0", true))
    }

    // contract: 0.6.0's save drops the `#copied` line it skipped; the copy runs again for the keys still unset
    @Test
    fun aMarkLostTo060sSaveCopiesOnlyTheKeysStillUnset() {
        val rows = listOf(
            Triple("乱序17's", KeyCopy.LUAN17, listOf("full/h" to "luan17/h", "full/s" to "luan17/s")),
            Triple("笔画's 3×3", KeyCopy.STROKE, listOf("t9/2" to "stroke/2", "t9/3" to "stroke/3")),
            Triple("笔画's 0", KeyCopy.STROKE_ZERO, listOf("fn/zero" to "stroke/0")),
        )
        assertRows(rows, { it.first }) { (_, copy, keys) ->
            val copied = KeyLists.parse(RustKeySettings.copied(copy, lists(keys[0].first to items("h")).serialize(), null).first)!!
            // set on the new key there, and on another old one
            val saved = keys.drop(1).fold(copied.plus(KeyId(keys[0].second), items("mine"))) { l, (old, _) -> l.plus(KeyId(old), items("s")) }
                .serialize().lines().filterNot { it.startsWith(SwipeSlots.COPIED) }.joinToString("\n")
            val again = KeyLists.parse(RustKeySettings.copied(copy, saved, null).first)!!
            assertEquals(saved, listOf(items("mine")) + keys.drop(1).map { items("s") }, keys.map { again[KeyId(it.second)] })
        }
    }

    @Test
    @Uat("ST-193")
    fun swipesAreCopiedEachWayApart() {
        val up = SwipeSlot.Text("hi")
        val text = SwipeSlots.Default.with("fn/mine", true, up).with("g18/nope", false, SwipeSlot.Empty).serialize()
        val out = SwipeSlots.parse(RustKeySettings.renamedSwipes(text, renames)!!)
        assertEquals(up, out.resolve("t1234abcd-k18/r1c1", true))
        assertEquals(false, out.isSet("t1234abcd-k18/r1c1", false))
        assertEquals(SwipeSlot.Empty, out.resolve("t1234abcd-k18/r1c3", false))
        assertEquals(up, out.resolve("fn/mine", true))
        // one the new name has: the user's
        val own = SwipeSlots.Default.with("fn/mine", true, up).with("t1234abcd-k18/r1c1", true, SwipeSlot.Text("mine"))
        assertNull(RustKeySettings.renamedSwipes(own.serialize(), renames))
        // none set, or none: nothing
        assertNull(RustKeySettings.renamedSwipes("", renames))
        assertNull(RustKeySettings.renamedSwipes(null, renames))
    }

    @Test
    @Uat("KB-393")
    fun aLaterVersionsCommandGoesAlongToTheNewName() {
        val q = mapOf("full/q" to "own/q")
        assertEquals(
            "@1\tfirst-up\nfull/q.up\tnext_thing\nfull/q.up.look\ttext\nown/q.up\tnext_thing\nown/q.up.look\ttext",
            RustKeySettings.renamedSwipes("@1\tfirst-up\nfull/q.up\tnext_thing\nfull/q.up.look\ttext", q),
        )
        assertNull("the user's own", RustKeySettings.renamedSwipes("@1\tfirst-up\nfull/q.up\tnext_thing\nown/q.up\tnone", q))
        assertNull("a later version's too", RustKeySettings.renamedSwipes("@1\tfirst-up\nfull/q.up\tnone\nown/q.up\tnext_thing", q))
    }

    @Test
    fun aNewInstallIsMarkedSoTheFullKeyboardsLaterSettingsAreNotCopied() {
        val (l, s) = RustKeySettings.copied(KeyCopy.LUAN17, KeyLists.HEADER, null)
        assertEquals(setOf("luan17"), KeyLists.parse(l)!!.copied)
        assertEquals(setOf("luan17"), SwipeSlots.parse(s!!).copied)
        // a later version's left as it is
        assertEquals(null to null, RustKeySettings.copied(KeyCopy.LUAN17, "@4\nfull/h\tset\t*\th", "@2\tx"))
    }

    @Test
    fun theMarkOutlivesEveryChangeAndARenamedPack() {
        val marked = KeyLists.parse(KeyLists.Empty.copied("luan17").serialize())!!
        assertEquals(setOf("luan17"), marked.copied)
        assertEquals(setOf("luan17"), marked.with(KeyId("full/a"), UserList(false, listOf("x")), null).without(listOf(KeyId("full/a"))).cleared().copied)
        val renamed = RustKeySettings.renamedLists(marked.with(KeyId("fn/mine"), UserList(false, listOf("x")), null).serialize(), renames)
        assertEquals(setOf("luan17"), KeyLists.parse(renamed)!!.copied)
        val slots = SwipeSlots.parse(SwipeSlots.Default.copied("luan17").serialize())
        assertEquals(setOf("luan17"), slots.with("fn/mine", true, SwipeSlot.Empty).without(listOf("fn/mine")).flippedAll(emptyList()).applied(slots.orientation).copied)
        val renamedSlots = RustKeySettings.renamedSwipes(slots.with("full/q", true, SwipeSlot.Text("x")).serialize(), mapOf("full/q" to "t1234abcd-k18/r1c1"))
        assertEquals(setOf("luan17"), SwipeSlots.parse(renamedSlots!!).copied)
    }
}
