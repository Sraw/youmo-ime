/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.input.address.AddressBook
import org.fcitx.fcitx5.android.input.address.AddressField
import org.fcitx.fcitx5.android.input.address.AddressLearning
import org.fcitx.fcitx5.android.input.address.AddressLists
import org.fcitx.fcitx5.android.input.address.AddressSuggestions
import org.junit.Test

/**
 * The Rust board crate's golden files for 网址和邮箱: the lists, the book, what is suggested and when a field is learned.
 * contract: read by lib/engine-rs/board/tests/address_parity.rs, which has the same state and answers.
 */
class AddressParityTest : KeyParity(SEED, "panels") {
    @Test
    fun kotlinAddressesAsTheGoldenFilesSay() {
        check("address-lists", { List(2) { List(random.nextInt(6)) { pick(ENTRIES) }.joinToString(pick(BREAKS)) } }, ::lists, cases = 1000)
        check("address-book", { listOf(bookLine()) + stored() }, ::book, cases = 5000)
        check("address-limits", { listOf("${random.nextInt(40, 80)}", "${random.nextInt(1, 9)}") }, ::limits, cases = 20)
        check("address-suggest", ::suggestCase, ::suggest, cases = 8000)
        check("address-learning", { listOf(learningLine()) }, ::learning, cases = 6000)
    }

    private fun lists(f: List<String>): List<Any?> = listOf(
        AddressLists.parse(f[0], AddressLists::emailEntry).joinToString(" "), AddressLists.parse(f[1], AddressLists::urlEntry).joinToString(" "),
        AddressBook.isAddress(f[0]),
    )

    private fun stored() = listOf(
        List(random.nextInt(6)) { "${pick(COUNTS)}\t${pick(SUFFIXES)}" }.joinToString(pick(BREAKS)),
        List(random.nextInt(14)) { "${pick(COUNTS)}\t${pick(ADDRESSES)}" }.joinToString(pick(BREAKS)),
    )

    private fun text() = List(random.nextInt(4)) { pick(ADDRESSES + HOSTS) }.joinToString(pick(listOf(" ", ",", "；", "\n")))

    private var started = false

    // a script of one book, read anew now and then
    private fun bookLine() = when (if (started) random.nextInt(9) else 0.also { started = true }) {
        0 -> "read"
        1 -> "merge"
        2 -> "forget ${pick(ADDRESSES)}"
        3 -> if (random.nextInt(4) == 0) "clear" else "merge"
        else -> {
            val (text, other) = List(2) { text().replace(' ', ',') }
            // one it started with, now there twice
            "left ${pick(AddressField.entries)} ${random.nextInt(4)} " + pick(listOf("$text ", "$text $other", "$text,$text $text"))
        }
    }

    private var book = AddressBook()

    private fun book(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        book = when (op[0]) {
            "read" -> AddressBook.parse(f[1], f[2])
            "merge" -> book.merged(AddressBook.parse(f[1], f[2]))
            "forget" -> book.forget(op[1])
            "clear" -> book.forgetAddresses()
            else -> op[2].toInt().let { n -> book.left(AddressField.valueOf(op[1]), op[3], LISTS[n / 2], remember = n % 2 == 1, started = op[4]) }
        }
        return listOf(book.serializeCounts(), book.serializeAddresses(), book.count("@qq.com"))
    }

    // more than is kept of each, and one more then
    private fun limits(f: List<String>): List<Any?> {
        val (n, step) = f.map(String::toInt)
        val (counts, addresses) = listOf("k", "a@b.c").map { name -> (1..n).joinToString("\n") { "${it * step % 11 + 1}\t$name$it" } }
        val all = AddressBook.parse(counts, addresses)
        val kept = all.left(AddressField.EMAIL, "new@qq.com", AddressLists(), remember = true)
        return listOf(all, all.merged(AddressBook.parse("", addresses.replace("a@", "b@"))), kept).flatMap { listOf(it.serializeCounts(), it.serializeAddresses()) } +
            listOf(253, 254, 255).map { AddressBook.isAddress("a".repeat(it - 6) + "@qq.co") }
    }

    private fun suggestCase(): List<String> {
        val field = pick(AddressField.entries)
        val token = pick(if (random.nextInt(8) == 0) ADDRESSES else if (field == AddressField.EMAIL) HEADS else HOSTS)
        val before = pick(listOf("", "", "x ", "你好，", "\n")) + if (random.nextInt(5) == 0) token.take(random.nextInt(token.length + 1)).dropLastWhile(Char::isHighSurrogate) else token
        val after = if (random.nextInt(3) > 0) pick(listOf("", "", " x")) else pick(listOf("/a", "m", ".com", ":80 ", "，b", "@qq.com", "?"))
        return listOf(field.name, before, after, "${random.nextInt(3)}", if (random.nextInt(6) == 0) "${random.nextInt(12)}" else "999") + stored()
    }

    private fun suggest(f: List<String>): List<Any?> {
        val n = f[3].toInt()
        val book = if (n == 2) null else AddressBook.parse(f[5], f[6])
        return AddressSuggestions.suggest(AddressField.valueOf(f[0]), f[1], f[2], LISTS[n % 2], book, f[4].toInt())
            .map { "${it.shown} ${it.text} ${it.cursor} ${it.deleteBefore} ${it.deleteAfter}" }.ifEmpty { listOf("none") }
    }

    private fun seen() = pick(listOf("unread", "long", "", "a", "a", "b", "a@qq.com", "\u3000"))

    private var began = false

    private fun learningLine() = when (if (began) random.nextInt(12) else 0.also { began = true }) {
        0 -> "new"
        in 1..5 -> "start ${pick(listOf("f", "f", "f", "g"))} ${pick(listOf("EMAIL", "EMAIL", "EMAIL", "URL", "null"))} ${random.nextInt(5) / 4} ${seen()}"
        6 -> "end ${random.nextInt(5) / 4}"
        else -> "seen ${seen()}"
    }

    private var learning = AddressLearning()

    private fun learning(f: List<String>): List<Any?> {
        val op = f[0].split(' ')
        val read = op.last() != "unread"
        val text = op.last().takeIf { read && it != "long" }
        val left = when (op[0]) {
            "new" -> null.also { learning = AddressLearning() }
            "start" -> learning.start(op[1], AddressField.entries.find { it.name == op[2] }, learns = true, text, read, cleared = op[3].toInt())
            "end" -> learning.end(op[1].toInt())
            else -> null.also { learning.seen(text, read) }
        }
        return listOf(left, learning.left()).map { l -> l?.let { "${it.field} ${it.text} ${it.started}" } }
    }

    private companion object {
        const val SEED = 20261213
        val BREAKS = listOf("\n", "\n", "\r\n", "\r")
        val ENTRIES = listOf("qq.com", "@QQ.com", " 163.com ", "com", ".COM", "..com", "", ".", "例子.中国", "a b.c", "a_b.c", "𠮷.com", "x-y.org", "@@a.b", "K.com", "😀.com", "a.", "com.cn", "\u00A0x.y", "me@qq.com", "ΑΣ.gr")
        val COUNTS = listOf("1", "2", "2", "3", "9", "0", "-1", "+4", "５", "x", "", "99999999999", "2147483647")
        val SUFFIXES = listOf("@qq.com", "@163.com", ".com", ".cn", ".com.cn", "@gmail.com", "", "a\tb", ".net", "@x.y")
        val ADDRESSES = listOf("me@qq.com", "ME@QQ.com", "you@163.com", "a+tag@gmail.com", "张三@qq.com", "me@x.y", "me@qq.com。", "a@b.com/x", "a@@b.c", "@qq.com", "nobody", "m@outlook.com", "Ünï@qq.com", "ünï@qq.com", "😀@126.com", "mi@qq.com", "n1@qq.com", "<a@b.c>")
        val HEADS = listOf("", "me", "m", "M", "me@", "me@q", "ME@Q", "me@qq.com", "me@1", "a+tag", "a+tag@g", "a@b+c", "张三", "a@b@c", "@", "@q", "n", "Ü", "me@qq.co", "me@x", "me@ı")
        val HOSTS = listOf("", "baidu", "Baidu.c", "baidu.com", "sina.com.c", "sina.cn.c", "https://", "https://www.", "http://a.b", "HTTP://X.CN", "a.co", "a.cO", "a/b", "a.com/b", "天气", "x_y-z", "a:80", ".c", "a.o", "a.com.cn", "b.n", "www.a.com?q#", "https://a.com:8", "a.ı", "a.ıo", "b.x.c")
        val LISTS = listOf(AddressLists(), AddressLists(listOf("qq.com", "x.y", "例子.中国", "ıx.y"), listOf(".com", ".中国", ".ıo", ".cn", ".x.cn", ".com.cn", ".co")))
    }
}
