/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.host.ChineseConverter
import org.fcitx.fcitx5.android.host.KeySyms
import org.fcitx.fcitx5.android.host.OpenCCData
import org.fcitx.fcitx5.android.host.VirtualHostClock
import java.io.File

/**
 * [HostDump]'s scripts through the host door: the Rust `HostCore` behind UniFFI's [RustHost], typing into the
 * [RustEngine] beside it, each entry's events as it returns them. The same lines as [HostDump] writes for the
 * Kotlin core, so the golden files hold a third implementation: the one the app is to call.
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
            converter = HostData.converter(repo),
            charSelectData = File(pkg, "unicode/charselectdata").readBytes(),
            clipboard = "",
        )
        val made = openHost(engines.rust as RustEngine, time(clock), RsHostSetup(null, firstRun, info, "HIGH"), modules)
        // the Kotlin core's making is told to no one
        val host = made.host
        events(host.configure(time(clock), options), out)
        for (l in lines.drop(setupLines.size)) line(host, engines, clock, l, out)
        host.closeHost()
        host.destroy()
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

    private fun line(host: RustHost, engines: RustEngines, clock: VirtualHostClock, line: String, out: StringBuilder) {
        if (line.startsWith("#")) return
        out.append(line).append('\n')
        when {
            line.startsWith("tick ") -> {
                clock.advance(line.removePrefix("tick ").toLong())
                events(host.tick(time(clock)), out)
            }
            line.startsWith("> ") -> call(host, engines, time(clock), line.removePrefix("> "), out)
            line.startsWith("? ") -> ask(host, time(clock), line.removePrefix("? "), out)
            else -> error("unknown line $line")
        }
    }

    @Suppress("CyclomaticComplexMethod", "LongMethod")
    private fun call(host: RustHost, engines: RustEngines, t: Time, entry: String, out: StringBuilder) {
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
                for (c in rest(0)) {
                    val r = host.sendKey(t, c.code, 0, false, true, -1, null)
                    events += r.events
                    took = took && r.answer
                }
                RsHostOut(took, events)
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
                RsHostOut(offers, emptyList())
            }
            "remember" -> remember(RsAction.Remember(int(0), int(1), rest(2)))
            "unremember" -> remember(RsAction.Unremember(HostDump.unesc(a[0]), HostDump.unesc(a[1])))
            "offershown" -> remember(RsAction.OfferShown(int(0)))
            else -> error("unknown entry $entry")
        }
        events(o, out)
        if (answers) out.append("= ${b(o.answer)}\n")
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

    private fun events(o: RsHostOut, out: StringBuilder) = o.events.forEach { event(it, out) }

    @Suppress("CyclomaticComplexMethod")
    private fun event(e: RsHostEvent, out: StringBuilder) {
        val line = when (e) {
            is RsHostEvent.Commit -> "commit\t${esc(e.text)}\t${e.cursor}"
            is RsHostEvent.ClientPreedit -> "clientpreedit\t${ft(e.text)}"
            is RsHostEvent.InputPanel -> "panel\t${ft(e.preedit)}\t${ft(e.auxUp)}\t${ft(e.auxDown)}\t${b(e.quickPhrase)}\t${b(e.code)}"
            is RsHostEvent.Candidates -> {
                out.append("e\tcandidates\t${e.total}\t${b(e.predicting)}\t${e.lead}\t${e.leadIn}\n")
                candidates(e.candidates, out)
                return
            }
            is RsHostEvent.Paged -> {
                out.append("e\tpaged\t${e.cursorIndex}\t${b(e.hasPrev)}\t${b(e.hasNext)}\t${hint(e.layoutHint)}\n")
                candidates(e.candidates, out)
                return
            }
            is RsHostEvent.Key -> "key\t${e.sym}\t${e.states}\t${e.unicode}\t${b(e.up)}\t${e.timestamp}"
            is RsHostEvent.DeleteSurrounding -> "delete\t${e.before}\t${e.after}"
            is RsHostEvent.InputMethodChanged -> "imchanged\t${e.im}"
            is RsHostEvent.SwitchInputMethod -> "switch\t${reason(e.reason)}\t${e.oldInputMethod}"
            is RsHostEvent.StatusArea -> {
                out.append("e\tstatus\t${e.im}\t${b(e.fullWidth)}\t${pairs(e.punctuation)}\n")
                statuses(e.entries, out)
                return
            }
            is RsHostEvent.PunctuationAsTyped -> "astyped\t${e.marks.map(HostDump::esc).sorted().joinToString(" ")}"
            is RsHostEvent.WordOffer -> e.offer?.let { o -> "offer\t${o.id}\t${o.words.joinToString(" ") { "${esc(it.text)}:${esc(it.code)}" }}" }
                ?: "offer\t-"
            is RsHostEvent.WordRemembered -> "remembered\t${esc(e.word.text)}\t${esc(e.word.code)}"
            is RsHostEvent.Tip -> "tip\t${esc(e.text)}"
            is RsHostEvent.QuickPhraseUsed -> e.entry.let { "quickused\t${esc(it.key)}\t${esc(it.content)}\t${esc(it.note)}\t${esc(it.folder)}\t${e.at}" }
            is RsHostEvent.QuickPhraseAdd -> "quickadd"
            is RsHostEvent.ProfileChanged -> "persist\tprofile\t${esc(e.text)}"
            is RsHostEvent.ConfChanged -> "persist\tconf\t${esc(e.path)}"
        }
        out.append("e\t").append(line).append('\n')
    }

    private companion object {
        fun time(clock: VirtualHostClock) = Time(clock.now(), clock.uptimeMillis(), 0)

        fun esc(s: String) = HostDump.esc(s)

        fun b(v: Boolean) = if (v) "1" else "0"

        fun ft(f: RsFormattedText) = f.strings.indices.joinToString(";") { "${esc(f.strings[it])}:${f.flags[it]}" } + "@${f.cursor}"

        fun pairs(p: List<RsTextPair>) = p.map { "${esc(it.key)}=${esc(it.value)}" }.sorted().joinToString(" ")

        fun candidates(list: List<RsCandidateEntry>, out: StringBuilder) = list.forEach { c ->
            out.append("c\t${esc(c.label)}\t${esc(c.text)}\t${esc(c.comment)}\t${c.readings.joinToString(" ") { esc(it) }}\n")
        }

        fun statuses(entries: List<RsStatusEntry>, out: StringBuilder) = entries.forEach { s ->
            out.append("s\t${s.id}\t${esc(s.name)}\t${esc(s.icon)}\t${esc(s.shortText)}\t${b(s.active)}\n")
        }

        fun hint(h: RsLayoutHint) = when (h) {
            RsLayoutHint.NOT_SET -> "NotSet"
            RsLayoutHint.VERTICAL -> "Vertical"
            RsLayoutHint.HORIZONTAL -> "Horizontal"
        }

        fun reason(r: RsSwitchReason) = when (r) {
            RsSwitchReason.TRIGGER -> "Trigger"
            RsSwitchReason.DEACTIVATE -> "Deactivate"
            RsSwitchReason.ALT_TRIGGER -> "AltTrigger"
            RsSwitchReason.ACTIVATE -> "Activate"
            RsSwitchReason.ENUMERATE -> "Enumerate"
            RsSwitchReason.GROUP_CHANGE -> "GroupChange"
            RsSwitchReason.CAPABILITY_CHANGED -> "CapabilityChanged"
            RsSwitchReason.OTHER -> "Other"
        }
    }
}

/** What the platform gives the host door: its data as values, read before the host is made. */
internal object HostData {
    /** [dir]'s files by their path in it. */
    fun dir(dir: File): Map<String, ByteArray> =
        dir.walkTopDown().filter { it.isFile }.associate { it.relativeTo(dir).invariantSeparatorsPath to it.readBytes() }

    fun converter(repo: File): ByteArray {
        val opencc = File(repo, "lib/ime-dict-tool/opencc")
        return OpenCCData.write(ChineseConverter.S2TW.map { OpenCCData.parse(File(opencc, "$it.txt").readText()) })
    }
}
