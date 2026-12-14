/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.Library
import com.sun.jna.Native
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.rs.ffi.Opened
import org.fcitx.fcitx5.android.engine.runtime.EnginesHost
import org.fcitx.fcitx5.android.engine.runtime.Keyboard
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.host.ChineseConverter
import org.fcitx.fcitx5.android.host.ChineseModules
import org.fcitx.fcitx5.android.host.EngineOptions
import org.fcitx.fcitx5.android.host.FilePkgDataDir
import org.fcitx.fcitx5.android.host.HostCore
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.host.HostEvents
import org.fcitx.fcitx5.android.host.Key
import org.fcitx.fcitx5.android.host.KeySyms
import org.fcitx.fcitx5.android.host.ModuleInputs
import org.fcitx.fcitx5.android.host.OpenCCData
import org.fcitx.fcitx5.android.host.Persist
import org.fcitx.fcitx5.android.host.PunctuationConfig
import org.fcitx.fcitx5.android.host.PunctuationProfile
import org.fcitx.fcitx5.android.host.QuickPhraseBook
import org.fcitx.fcitx5.android.host.QuickPhraseEntry
import org.fcitx.fcitx5.android.host.QuickPhraseHooks
import org.fcitx.fcitx5.android.host.QuickPhraseTable
import org.fcitx.fcitx5.android.host.StatusEntry
import org.fcitx.fcitx5.android.host.VirtualHostClock
import org.fcitx.fcitx5.android.host.testProfile
import java.io.File
import java.nio.ByteBuffer

/**
 * HostDump on the Kotlin [HostCore]: a script of the app's calls, each line echoed and followed by what the core
 * answered and told, as lib/engine-rs/host/src/host_dump.rs writes them for the Rust one. Both run the Rust engine
 * over the same files ([parity]'s `fixture.data` and `engine/files`) with the app's module data ([repo]'s).
 */
class HostDump(private val parity: File, private val repo: File) {

    private class Setup {
        var halfWidth = false
        var chttrans = emptySet<String>()
        var info = true
        var firstRun = true
        val options = EngineOptions()
    }

    fun run(script: String): String {
        val out = StringBuilder()
        val lines = script.lines().filter { it.isNotEmpty() }
        val setup = Setup()
        val setupLines = lines.takeWhile { it.startsWith("@") }
        for (l in setupLines) {
            val (key, value) = l.removePrefix("@").let { it.substringBefore(' ') to it.substringAfter(' ', "") }
            when (key) {
                "halfwidth" -> setup.halfWidth = value == "1"
                "chttrans" -> setup.chttrans = list(value).toSet()
                "info" -> setup.info = value == "1"
                "firstrun" -> setup.firstRun = value == "1"
                "options" -> setup.options.load(unesc(value))
                else -> error("unknown setup line $l")
            }
            out.append(l).append('\n')
        }
        val clock = VirtualHostClock(EPOCH)
        val engines = RustEngines(RustEngines.Parts(open = ::open, clock = clock, background = false))
        // the Rust core's making is told to no one: neither is this one's
        var recording = false
        val modules = ChineseModules(inputs(setup, clock, out) { recording })
        val core = HostCore(
            EnginesHost(engines), clock, testProfile(), firstRun = setup.firstRun, showInputMethodInformation = setup.info,
            persist = { if (recording) persisted(it, out) }, modules = modules::build,
        )
        core.events += HostEvents { if (recording) event(it, out) }
        recording = true
        core.configure(setup.options)
        try {
            for (l in lines.drop(setupLines.size)) line(core, modules, engines, clock, l, out)
        } finally {
            engines.close()
            // ownkeys's, a global the next run would type through
            NineKeyLetters.clearInUse()
        }
        return out.toString()
    }

    private fun inputs(setup: Setup, clock: VirtualHostClock, out: StringBuilder, recording: () -> Boolean): ModuleInputs {
        val opencc = File(repo, "lib/ime-dict-tool/opencc")
        val converter by lazy {
            val dicts = ChineseConverter.S2TW.map { OpenCCData.parse(File(opencc, "$it.txt").readText()) }
            ChineseConverter.s2tw(OpenCCData.read(ByteBuffer.wrap(OpenCCData.write(dicts))))
        }
        val hooks = object : QuickPhraseHooks {
            override fun used(entry: QuickPhraseEntry, at: Long) {
                if (recording()) out.append("e\tquickused\t${esc(entry.key)}\t${esc(entry.content)}\t${esc(entry.note)}\t${esc(entry.folder)}\t$at\n")
            }

            override fun add() {
                if (recording()) out.append("e\tquickadd\n")
            }

            override fun now() = clock.now()
        }
        return ModuleInputs(
            punctuationProfile(),
            PunctuationConfig(halfWidthAfterLatinOrNumber = setup.halfWidth),
            chttransEnabled = setup.chttrans,
            converter = { converter },
            quickPhrases = book(mine = true).let { book -> { book } },
            quickPhraseHooks = hooks,
            charSelectData = { File(pkg, "unicode/charselectdata").readBytes() },
        )
    }

    private val pkg get() = File(repo, "app/src/main/host-assets/pkgdata")

    private fun punctuationProfile() = PunctuationProfile.parse(File(pkg, "punctuation/punc.mb.zh_CN").readText())

    // quick input's files, with the user's own entries or none
    private fun book(mine: Boolean): QuickPhraseBook {
        val table = QuickPhraseTable.load(
            listOf(FilePkgDataDir(File(repo, "lib/ime-core/src/test/resources/host/quickphrase-fixture/user")), FilePkgDataDir(pkg)),
        )
        val entries = listOf("https://www.baidu.com" to "百度", "https://www.sina.com.cn" to "新浪").map { QuickPhraseEntry("wz", it.first, it.second) }
        return QuickPhraseBook(table, if (mine) entries else emptyList())
    }

    // KotlinHost.readModuleFilesNow's module part (the app's own steps left out: the keys' marks kept, 简繁 published)
    private fun reload(core: HostCore, modules: ChineseModules, halfWidth: Boolean, chttrans: Set<String>, mine: Boolean) = core.batch {
        modules.punctuation.setProfile(punctuationProfile())
        val config = PunctuationConfig(halfWidthAfterLatinOrNumber = halfWidth)
        // read, not changed: saved only where it differs
        if (config != modules.punctuation.config) modules.punctuation.setConfig(config)
        modules.chttrans.reload(chttrans)
        core.contexts.active?.let(core::updateStatusArea)
        modules.quickPhrase.reload(book(mine))
        core.refreshQuickPhrase()
    }

    private fun line(core: HostCore, modules: ChineseModules, engines: RustEngines, clock: VirtualHostClock, line: String, out: StringBuilder) {
        if (line.startsWith("#")) return
        out.append(line).append('\n')
        when {
            line.startsWith("tick ") -> clock.advance(line.removePrefix("tick ").toLong())
            line.startsWith("> ") -> call(core, modules, engines, line.removePrefix("> "), out)
            line.startsWith("? ") -> ask(core, modules, clock, line.removePrefix("? "), out)
            else -> error("unknown line $line")
        }
    }

    @Suppress("CyclomaticComplexMethod", "LongMethod")
    private fun call(core: HostCore, modules: ChineseModules, engines: RustEngines, entry: String, out: StringBuilder) {
        val verb = entry.substringBefore(' ')
        val a = entry.substringAfter(' ', "").split(' ')
        fun int(i: Int) = a[i].toInt()
        fun rest(i: Int) = unesc(a.drop(i).joinToString(" "))
        val answer: Boolean? = when (verb) {
            "activate" -> null.also { core.activate(int(0)) }
            "deactivate" -> null.also { core.deactivate(int(0)) }
            "focus" -> null.also { core.focus(a[0] == "1") }
            "focusoutin" -> null.also { core.focusOutIn() }
            "caps" -> null.also { core.setCapabilities(a[0].toLong()) }
            "key" -> {
                val flags = a.drop(2)
                val ts = flags.firstNotNullOfOrNull { it.removePrefix("ts=").takeIf { t -> t != it } }?.toInt() ?: -1
                core.sendKey(Key(int(0), int(1)), release = "up" in flags, virtual = "virtual" in flags, timestamp = ts)
            }
            "type" -> {
                var took = true
                for (c in rest(0)) {
                    val r = core.sendKey(Key(c.code), virtual = true)
                    took = took && r
                }
                took
            }
            "select" -> core.select(int(0), if (a.size > 1) rest(1) else "")
            "quick" -> null.also { core.triggerQuickPhrase() }
            "requick" -> null.also { core.refreshQuickPhrase() }
            "unicode" -> null.also { core.triggerUnicode() }
            "action" -> null.also { core.activateAction(int(0)) }
            "options" -> null.also { core.configure(EngineOptions().apply { load(rest(0)) }) }
            "reset" -> null.also { core.reset(a[0] == "drop") }
            "commitcode" -> core.commitCode()
            "droppred" -> core.dropPredictions()
            "cursor" -> null.also { core.moveCursor(int(0)) }
            // EngineBridge.syncOwnKeys: the Kotlin core leaves them to the app
            "ownkeys" -> null.also { rest(0).let { own -> engines.settings = engines.settings.copy(ownKeys = own.takeIf { it != "-" }?.split(',')) } }
            "reload" -> null.also { reload(core, modules, a[0] == "1", if (a[1] == "-") emptySet() else list(a[1]).toSet(), a[2] == "1") }
            "candaction" -> null.also { core.triggerCandidateAction(int(0), int(1), rest(2)) }
            // no text: the one shown at the index, as the random scripts cannot know it
            "act" -> core.actOnCandidate(int(0), int(1), if (a.size > 2) rest(2) else core.candidates(int(0), 1).firstOrNull()?.text.orEmpty())
            "paging" -> null.also { core.setCandidatePagingMode(int(0)) }
            "page" -> null.also { core.offsetCandidatePage(int(0)) }
            "toggle" -> null.also { core.toggle() }
            "enumerate" -> null.also { core.enumerate(a[0] == "1") }
            "im" -> null.also { core.setCurrentInputMethod(a[0]) }
            "switch" -> null.also { core.switchInputMethod(a[0]) }
            "ims" -> null.also { core.setInputMethods(list(a[0])) }
            // the platform's, beside the core: the field's text told to the engines, the offer strip's taps
            "context" -> rest(1).let { before ->
                fun flag(f: Char) = f in a[0]
                engines.context(
                    core.currentInputMethod(), before, flag('l'), cleared = flag('c'), started = flag('s'),
                    after = null, selected = flag('x'), said = flag('S'),
                )
            }
            "remember" -> remember(core, Action.Remember(int(0), int(1), rest(2)))
            "unremember" -> remember(core, Action.Unremember(unesc(a[0]), unesc(a[1])))
            "offershown" -> remember(core, Action.OfferShown(int(0)))
            else -> error("unknown entry $entry")
        }
        if (answer != null) out.append("= ${b(answer)}\n")
    }

    private fun remember(core: HostCore, payload: Action) =
        core.sendKey(Key(KeySyms.fromUnicode(Keyboard.REMEMBER)), virtual = true, payload = payload)

    private fun ask(core: HostCore, modules: ChineseModules, clock: VirtualHostClock, question: String, out: StringBuilder) {
        val verb = question.substringBefore(' ')
        val args = question.substringAfter(' ', "")
        val a = args.split(' ')
        when (verb) {
            "empty" -> out.append("= ${b(core.isEmpty())}\n")
            "im" -> out.append("= ${core.currentInputMethod()}\n")
            "candidates" -> core.candidates(a[0].toInt(), a[1].toInt()).let {
                out.append("= ${it.size}\n")
                candidates(it, out)
            }
            "actions" -> core.candidateActions(a[0].toInt()).forEach { out.append("a\t${it.id}\t${esc(it.text)}\n") }
            "status" -> statuses(core.statusArea(), out)
            "punc" -> out.append("= ${pairs(core.punctuationKeys())}\n")
            "startpunc" -> out.append("= ${pairs(core.startPunctuationKeys())}\n")
            "shown" -> out.append("= ${esc(core.shownText(unesc(args)))}\n")
            "profile" -> out.append("= ${esc(core.profile.text())}\n")
            "conf" -> out.append("= ${modules.conf(a[0], if (a.size > 1) unesc(args.substringAfter(' ')) else null)?.let { esc(it) } ?: "-"}\n")
            "due" -> out.append("= ${clock.nextDue ?: "-"}\n")
            else -> error("unknown question $question")
        }
    }

    private fun persisted(p: Persist, out: StringBuilder) {
        when (p) {
            is Persist.ProfileChanged -> out.append("e\tpersist\tprofile\t${esc(p.profile.text())}\n")
            is Persist.ConfChanged -> out.append("e\tpersist\tconf\t${esc(p.conf)}\n")
        }
    }

    internal fun event(e: HostEvent, out: StringBuilder) {
        val line = when {
            e is HostEvent.Commit -> "commit\t${esc(e.text)}\t${e.cursor}"
            e is HostEvent.ClientPreedit -> "clientpreedit\t${ft(e.text)}"
            e is HostEvent.InputPanel -> "panel\t${ft(e.preedit)}\t${ft(e.auxUp)}\t${ft(e.auxDown)}\t${b(e.quickPhrase)}\t${b(e.code)}"
            e is HostEvent.Candidates -> {
                out.append("e\tcandidates\t${e.total}\t${b(e.predicting)}\t${e.lead}\t${e.leadIn}\n")
                candidates(e.candidates, out)
                return
            }
            e is HostEvent.Paged -> {
                out.append("e\tpaged\t${e.cursorIndex}\t${b(e.hasPrev)}\t${b(e.hasNext)}\t${e.layoutHint.name}\n")
                candidates(e.candidates, out)
                return
            }
            e is HostEvent.Key -> "key\t${e.sym}\t${e.states}\t${e.unicode}\t${b(e.up)}\t${e.timestamp}"
            e is HostEvent.DeleteSurrounding -> "delete\t${e.before}\t${e.after}"
            e is HostEvent.InputMethodChanged -> "imchanged\t${e.im}"
            e is HostEvent.SwitchInputMethod -> "switch\t${e.reason.name}\t${e.oldInputMethod}"
            e is HostEvent.StatusArea -> {
                out.append("e\tstatus\t${e.im}\t${b(e.fullWidth)}\t${pairs(e.punctuation.orEmpty())}\n")
                statuses(e.entries, out)
                return
            }
            e is HostEvent.PunctuationAsTyped -> "astyped\t${e.marks.map(::esc).sorted().joinToString(" ")}"
            e is HostEvent.WordOffer -> e.offer?.let { o -> "offer\t${o.id}\t${o.words.joinToString(" ") { "${esc(it.text)}:${esc(it.code)}" }}" }
                ?: "offer\t-"
            e is HostEvent.WordRemembered -> "remembered\t${esc(e.word.text)}\t${esc(e.word.code)}"
            e is HostEvent.Tip -> "tip\t${esc(e.text)}"
            else -> error("not dumped: $e")
        }
        out.append("e\t").append(line).append('\n')
    }

    private fun candidates(list: List<CandidateWord>, out: StringBuilder) = list.forEach { c ->
        out.append("c\t${esc(c.label)}\t${esc(c.text)}\t${esc(c.comment)}\t${c.readings.joinToString(" ") { esc(it) }}\n")
    }

    private fun statuses(entries: List<StatusEntry>, out: StringBuilder) = entries.forEach { s ->
        out.append("s\t${s.id}\t${esc(s.name)}\t${esc(s.icon)}\t${esc(s.shortText)}\t${b(s.active)}\n")
    }

    internal fun open(path: String): Opened {
        val file = if (path == InputMethodCatalog.PINYIN_DATA) File(parity, "fixture.data") else File(parity, "engine/files/$path")
        val fd = if (file.isFile) libc.open(file.path, 0) else -1
        return if (fd < 0) Opened.Missing("no $path") else Opened.Region(fd, 0u, file.length().toULong())
    }

    private interface LibC : Library {
        fun open(path: String, flags: Int): Int
    }

    companion object {
        /** The engines' wall clock at the host's uptime 0. */
        const val EPOCH = 1_765_000_000_000L


        private val libc: LibC by lazy { Native.load("c", LibC::class.java) }

        private fun b(v: Boolean) = if (v) "1" else "0"

        private fun list(s: String) = s.split(',').filter { it.isNotEmpty() }

        private fun pairs(p: Map<String, String>) = p.map { (k, v) -> "${esc(k)}=${esc(v)}" }.sorted().joinToString(" ")

        private fun ft(f: FormattedText) = f.strings.indices.joinToString(";") { "${esc(f.strings[it])}:${f.flags[it]}" } + "@${f.cursor}"

        fun esc(s: String) = buildString {
            for (c in s) {
                when (c) {
                    '\\' -> append("\\\\")
                    '\t' -> append("\\t")
                    '\n' -> append("\\n")
                    '\r' -> append("\\r")
                    else -> append(c)
                }
            }
        }

        fun unesc(s: String) = buildString {
            var i = 0
            while (i < s.length) {
                val c = s[i++]
                when {
                    c != '\\' -> append(c)
                    // a lone backslash at the end stays one
                    i == s.length -> append('\\')
                    else -> when (val o = s[i++]) {
                        't' -> append('\t')
                        'n' -> append('\n')
                        'r' -> append('\r')
                        else -> append(o)
                    }
                }
            }
        }
    }
}
