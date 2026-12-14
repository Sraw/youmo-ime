/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.RsAction
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCandidateEntry
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHostEvent
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHostOut
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHostSetup
import org.fcitx.fcitx5.android.engine.rs.ffi.RsModuleData
import org.fcitx.fcitx5.android.engine.rs.ffi.RsModuleFiles
import org.fcitx.fcitx5.android.engine.rs.ffi.RsModuleInputs
import org.fcitx.fcitx5.android.engine.rs.ffi.RsQuickPhraseEntry
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSettings
import org.fcitx.fcitx5.android.engine.rs.ffi.RsStatusEntry
import org.fcitx.fcitx5.android.engine.rs.ffi.RsTextPair
import org.fcitx.fcitx5.android.engine.rs.ffi.RustHost
import org.fcitx.fcitx5.android.engine.rs.ffi.Time
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.host.ChineseConverter
import org.fcitx.fcitx5.android.host.KeySyms
import org.fcitx.fcitx5.android.host.OpenCCData
import org.fcitx.fcitx5.android.host.VirtualHostClock
import java.io.File

/**
 * [HostDump]'s scripts through the host door: the Rust `HostCore` behind [RustHostDoor], typing into the
 * [RustEngine] beside it, each entry's events as the door decodes them, written by [HostDump]'s own writer. The same
 * lines as for the Kotlin core, so the golden files hold a third implementation: the one the app is to call.
 */
class RustHostDump(private val parity: File, private val repo: File) {

    private val files = HostDump(parity, repo)

    fun run(script: String): String {
        val out = StringBuilder()
        val lines = script.lines().filter { it.isNotEmpty() }
        val setupLines = lines.takeWhile { it.startsWith("@") }
        var halfWidth = false
        var chttrans = emptyList<String>()
        var info = true
        var firstRun = true
        var options = ""
        for (l in setupLines) {
            val (key, value) = l.removePrefix("@").let { it.substringBefore(' ') to it.substringAfter(' ', "") }
            when (key) {
                "halfwidth" -> halfWidth = value == "1"
                "chttrans" -> chttrans = value.split(',').filter { it.isNotEmpty() }
                "info" -> info = value == "1"
                "firstrun" -> firstRun = value == "1"
                "options" -> options = HostDump.unesc(value)
                else -> error("unknown setup line $l")
            }
            out.append(l).append('\n')
        }
        // the engines' clock, for the platform's own calls (context); the host's entries bring theirs
        val clock = VirtualHostClock(HostDump.EPOCH)
        val engines = RustEngines(RustEngines.Parts(open = files::open, clock = clock, background = false))
        val pkg = File(repo, "app/src/main/host-assets/pkgdata")
        val modules = RsModuleInputs(
            files = files(halfWidth, chttrans, mine = true),
            background = false,
            data = HostData.data(HostData.converter(repo), File(pkg, "unicode/charselectdata").readBytes()),
        )
        // the Kotlin core's making is told to no one
        val (door, _) = RustHostDoor.open(engines, RsHostSetup(null, firstRun, info, "HIGH", null), modules)
        events(door.configure(options), out)
        for (l in lines.drop(setupLines.size)) line(door, engines, clock, l, out)
        door.close()
        engines.close()
        return out.toString()
    }

    // the module files as the platform reads them: with the user's own quick input entries or none
    private fun files(halfWidth: Boolean, chttrans: List<String>, mine: Boolean): RsModuleFiles {
        val pkg = File(repo, "app/src/main/host-assets/pkgdata")
        return RsModuleFiles(
            punctuation = File(pkg, "punctuation/punc.mb.zh_CN").readText(),
            punctuationEnabled = true,
            halfWidthAfterLatinOrNumber = halfWidth,
            typePairedTogether = false,
            chttransEnabled = chttrans,
            quickPhraseDirs = listOf(File(repo, "lib/ime-core/src/test/resources/host/quickphrase-fixture/user"), pkg).map(HostData::dir),
            mine = if (mine) listOf("https://www.baidu.com" to "百度", "https://www.sina.com.cn" to "新浪").map { RsQuickPhraseEntry("wz", it.first, it.second, "") } else emptyList(),
            used = emptyList(),
        )
    }

    private fun line(door: RustHostDoor, engines: RustEngines, clock: VirtualHostClock, line: String, out: StringBuilder) {
        if (line.startsWith("#")) return
        out.append(line).append('\n')
        when {
            line.startsWith("tick ") -> {
                clock.advance(line.removePrefix("tick ").toLong())
                events(door.tick(), out)
            }
            line.startsWith("> ") -> call(door, engines, line.removePrefix("> "), out)
            line.startsWith("? ") -> door.ask { ask(this, it, line.removePrefix("? "), out) }
            else -> error("unknown line $line")
        }
    }

    private fun call(door: RustHostDoor, engines: RustEngines, entry: String, out: StringBuilder) {
        var answers = true
        val o = door.enter { t -> rsCall(this, engines, t, entry) { answers = false } }
        events(o, out)
        if (answers) out.append("= ${b(o.answer)}\n")
    }

    @Suppress("CyclomaticComplexMethod", "LongMethod")
    private fun rsCall(host: RustHost, engines: RustEngines, t: Time, entry: String, noAnswer: () -> Unit): RsHostOut {
        val verb = entry.substringBefore(' ')
        val a = entry.substringAfter(' ', "").split(' ')
        fun int(i: Int) = a[i].toInt()
        fun rest(i: Int) = HostDump.unesc(a.drop(i).joinToString(" "))
        fun remember(payload: RsAction) = host.sendKey(t, KeySyms.fromUnicode(Keyboard.REMEMBER), 0, false, true, -1, payload)
        var answers = true
        val o: RsHostOut = when (verb) {
            "activate" -> host.activate(t, int(0)).also { answers = false }
            "deactivate" -> host.deactivate(t, int(0)).also { answers = false }
            "focus" -> host.focus(t, a[0] == "1").also { answers = false }
            "focusoutin" -> host.focusOutIn(t).also { answers = false }
            "caps" -> host.setCapabilities(t, a[0].toLong()).also { answers = false }
            "key" -> {
                val flags = a.drop(2)
                val ts = flags.firstNotNullOfOrNull { it.removePrefix("ts=").takeIf { s -> s != it } }?.toInt() ?: -1
                host.sendKey(t, int(0), int(1), "up" in flags, "virtual" in flags, ts, null)
            }
            "type" -> {
                var took = true
                val events = ArrayList<RsHostEvent>()
                var settings: RsSettings? = null
                for (c in rest(0)) {
                    val r = host.sendKey(t, c.code, 0, false, true, -1, null)
                    events += r.events
                    took = took && r.answer
                    settings = r.settings ?: settings
                }
                RsHostOut(took, events, null, settings, null)
            }
            "select" -> host.select(t, int(0), if (a.size > 1) rest(1) else "")
            "quick" -> host.triggerQuickPhrase(t).also { answers = false }
            "requick" -> host.refreshQuickPhrase(t).also { answers = false }
            "unicode" -> host.triggerUnicode(t).also { answers = false }
            "action" -> host.activateAction(t, int(0)).also { answers = false }
            "options" -> host.configure(t, rest(0)).also { answers = false }
            "reset" -> host.reset(t, a[0] == "drop").also { answers = false }
            "commitcode" -> host.commitCode(t)
            "droppred" -> host.dropPredictions(t)
            "cursor" -> host.moveCursor(t, int(0)).also { answers = false }
            "ownkeys" -> host.setOwnKeys(t, rest(0).takeIf { it != "-" }?.split(',')).also { answers = false }
            "reload" -> host.reloadModules(t, files(a[0] == "1", if (a[1] == "-") emptyList() else a[1].split(',').filter { it.isNotEmpty() }, a[2] == "1")).also { answers = false }
            "candaction" -> host.triggerCandidateAction(t, int(0), int(1), rest(2)).also { answers = false }
            "act" -> host.actOnCandidate(t, int(0), int(1), if (a.size > 2) rest(2) else host.candidates(t, int(0), 1).firstOrNull()?.text.orEmpty())
            "paging" -> host.setCandidatePagingMode(t, int(0)).also { answers = false }
            "page" -> host.offsetCandidatePage(t, int(0)).also { answers = false }
            "toggle" -> host.toggle(t).also { answers = false }
            "enumerate" -> host.enumerate(t, a[0] == "1").also { answers = false }
            "im" -> host.setCurrentInputMethod(t, a[0]).also { answers = false }
            "switch" -> host.switchInputMethod(t, a[0]).also { answers = false }
            "ims" -> host.setInputMethods(t, a[0].split(',').filter { it.isNotEmpty() }).also { answers = false }
            "context" -> {
                fun flag(f: Char) = f in a[0]
                val offers = engines.context(
                    host.currentInputMethod(), rest(1), flag('l'), cleared = flag('c'), started = flag('s'),
                    after = null, selected = flag('x'), said = flag('S'),
                )
                RsHostOut(offers, emptyList(), null, null, null)
            }
            "remember" -> remember(RsAction.Remember(int(0), int(1), rest(2)))
            "unremember" -> remember(RsAction.Unremember(HostDump.unesc(a[0]), HostDump.unesc(a[1])))
            "offershown" -> remember(RsAction.OfferShown(int(0)))
            else -> error("unknown entry $entry")
        }
        if (!answers) noAnswer()
        return o
    }

    private fun ask(host: RustHost, t: Time, question: String, out: StringBuilder) {
        val verb = question.substringBefore(' ')
        val args = question.substringAfter(' ', "")
        val a = args.split(' ')
        when (verb) {
            "empty" -> out.append("= ${b(host.isEmpty())}\n")
            "im" -> out.append("= ${host.currentInputMethod()}\n")
            "candidates" -> host.candidates(t, a[0].toInt(), a[1].toInt()).let {
                out.append("= ${it.size}\n")
                candidates(it, out)
            }
            "actions" -> host.candidateActions(t, a[0].toInt()).forEach { out.append("a\t${it.id}\t${esc(it.text)}\n") }
            "status" -> statuses(host.statusArea(), out)
            "punc" -> out.append("= ${pairs(host.punctuationKeys())}\n")
            "startpunc" -> out.append("= ${pairs(host.startPunctuationKeys())}\n")
            "shown" -> out.append("= ${esc(host.shownText(t, HostDump.unesc(args)))}\n")
            "profile" -> out.append("= ${esc(host.profile())}\n")
            "conf" -> out.append("= ${host.conf(a[0], if (a.size > 1) HostDump.unesc(args.substringAfter(' ')) else null)?.let { esc(it) } ?: "-"}\n")
            "due" -> out.append("= ${host.nextDue() ?: "-"}\n")
            else -> error("unknown question $question")
        }
    }

    private fun events(o: HostOut, out: StringBuilder) = o.told.forEach { t ->
        val line = when (t) {
            is HostTold.Event -> return@forEach files.event(t.event, out)
            is HostTold.QuickPhraseUsed -> t.entry.let { "quickused\t${esc(it.key)}\t${esc(it.content)}\t${esc(it.note)}\t${esc(it.folder)}\t${t.at}" }
            is HostTold.QuickPhraseAdd -> "quickadd"
            is HostTold.ProfileChanged -> "persist\tprofile\t${esc(t.text)}"
            is HostTold.ConfChanged -> "persist\tconf\t${esc(t.path)}"
        }
        out.append("e\t").append(line).append('\n')
    }

    private companion object {
        fun esc(s: String) = HostDump.esc(s)

        fun b(v: Boolean) = if (v) "1" else "0"

        fun pairs(p: List<RsTextPair>) = p.map { "${esc(it.key)}=${esc(it.value)}" }.sorted().joinToString(" ")

        fun candidates(list: List<RsCandidateEntry>, out: StringBuilder) = list.forEach { c ->
            out.append("c\t${esc(c.label)}\t${esc(c.text)}\t${esc(c.comment)}\t${c.readings.joinToString(" ") { esc(it) }}\n")
        }

        fun statuses(entries: List<RsStatusEntry>, out: StringBuilder) = entries.forEach { s ->
            out.append("s\t${s.id}\t${esc(s.name)}\t${esc(s.icon)}\t${esc(s.shortText)}\t${b(s.active)}\n")
        }
    }
}

/** What the platform gives the host door: its data as values, read before the host is made. */
internal object HostData {
    /** [dir]'s files by their path in it. */
    fun dir(dir: File): Map<String, ByteArray> =
        dir.walkTopDown().filter { it.isFile }.associate { it.relativeTo(dir).invariantSeparatorsPath to it.readBytes() }

    /** The app's module data, read already. */
    fun data(converter: ByteArray?, charSelect: ByteArray?) = object : RsModuleData {
        override fun converter() = converter
        override fun charSelectData() = charSelect
    }

    fun converter(repo: File): ByteArray {
        val opencc = File(repo, "lib/ime-dict-tool/opencc")
        return OpenCCData.write(ChineseConverter.S2TW.map { OpenCCData.parse(File(opencc, "$it.txt").readText()) })
    }
}
