/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.eval

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.data.PinyinDataBuilder
import org.fcitx.fcitx5.android.engine.data.ReadingSource
import org.fcitx.fcitx5.android.engine.pinyin.Syllables
import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.junit.Rule
import org.junit.Test
import java.io.File

/**
 * The Rust engine's golden files for voice's edits through the engine (lib/engine-rs/parity/engine-ops/voice-*.tsv):
 * [EngineDump] scripts written by hand over a made-up `voice.data` of characters read alike, with [EngineDumpMore]'s
 * voice lines: voice text deleted, selected and typed again, the asks confirmed, remembered and taken back, the
 * user's words offered and put in, n-best lists reranked with and without them, and same-sounding writings.
 * `voice-levels.tsv` runs over engine-ops' files (生僻字屏蔽's levels), the others over none. `-Pparity.record=true`
 * writes them anew.
 * contract: lib/engine-rs/parity/engine-ops/voice-*.tsv, read by lib/engine-rs/core/tests/voice_parity.rs; mutation cannot see it.
 */
class VoiceOpsParityTest {
    @get:Rule
    val golden = SameLines()

    @Test
    fun kotlinEnginesFollowVoiceAsTheGoldenFilesSay() {
        val parity = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")
        val dir = File(parity, "engine-ops")
        val data = File(dir, "voice.data")
        val files = File(dir, "files")
        val cases = CASES.indices.map { "voice-$it.tsv" to null } + ("voice-levels.tsv" to files)
        val scripts = CASES.map { c -> Script().also { c(it) }.lines } + listOf(Script().also { levels(it) }.lines)
        if (System.getProperty("parity.record") == "true") {
            data.writeBytes(data())
            cases.forEachIndexed { i, (name, f) -> File(dir, name).bufferedWriter().use { EngineDump.run(data, f, scripts[i].asSequence(), it) } }
        }
        // the data and each case's script as made now: a case changed and not recorded fails here, not silently
        golden.checkBytes(data.name, data.readBytes(), data())
        cases.forEachIndexed { i, (name, f) ->
            val expected = File(dir, name).readText()
            val script = expected.lineSequence().filter { it.isNotEmpty() && (it[0] in "@?!" || it.startsWith("e\t")) }.toList()
            golden.check("$name script", script, scripts[i])
            val actual = StringBuilder().also { EngineDump.run(data, f, script.asSequence(), it) }.toString()
            golden.check(name, expected.lines(), actual.lines())
        }
    }

    private class Script {
        val lines = ArrayList<String>()

        fun line(vararg fields: String) {
            lines += fields.joinToString("\t")
        }

        private fun esc(s: String?) = s?.let(SessionDump::esc) ?: "-"

        /** Voice put [text] in, the field before the cursor then [before]. */
        fun said(text: String, before: String? = text, hinted: Boolean = false) = line("@voicesaid", esc(text), esc(before), if (hinted) "1" else "0")

        fun stretches(vararg texts: String) = line("@voicestretches", *texts.map(SessionDump::esc).toTypedArray())

        fun back(n: Int = 1, im: String = InputMethodCatalog.PINYIN) = repeat(n) { line("e", im, "${EngineEvent.BACKSPACE}", "0", "1") }

        /** [letters] typed, then the candidate at [pick] (none: left composing). */
        fun type(letters: String, pick: Int? = 0, im: String = InputMethodCatalog.PINYIN) {
            for (c in letters) line("e", im, "${EngineEvent.CHAR}", "${c.code}", "1")
            pick?.let { line("e", im, "${EngineEvent.PICK}", "$it", "1") }
        }

        fun context(before: String, after: String? = null, flags: String = "-", learning: Boolean = true) =
            line("@context", InputMethodCatalog.PINYIN, if (learning) "on" else "off", esc(before), flags, esc(after))

        /** The app's report of the last commit, then its read of the field around the cursor: `^` the commit. */
        fun asked(before: String?, after: String? = null) {
            line("?voiceputin", "^")
            line("?voiceconfirm", esc(before), esc(after))
        }

        fun cands(vararg texts: String) = texts.forEach { line("?voicecands", esc(it)) }

        fun pick(before: String, text: String, vararg blocked: String) = line("?voicepick", esc(before), esc(text), *blocked.map(SessionDump::esc).toTypedArray())

        fun rerank(before: String, vararg nbest: Pair<String, Float>) =
            line("?voicererank", esc(before), *nbest.flatMap { (t, s) -> listOf(esc(t), "$s") }.toTypedArray())

        fun words() {
            line("?words", "ADDED")
            line("?words", "LEARNED")
            line("?words", "BLOCKED")
        }
    }

    private companion object {
        /** Syllable, then its characters with their tones, commonest first; `+` marks a reading only a second source gives. */
        const val CHARS = """
            xu 徐2 许3 须1 序4 续4 旭4
            jing 静4 敬4 镜4 婧4 京1 经1 精1 晶1
            li 李3 理3 里3 力4 丽4 立4 黎2
            ming 明2 名2 鸣2 铭2
            hua 华2 花1 话4 画4 化4
            wei 伟3 为2 未4 微1 维2 薇1
            zhang 张1 章1 长3 涨3
            chang 长2 常2 场3 唱4
            ting 婷2 停2 庭2 听1
            shi 是4 时2 十2 事4 市4 诗1 石2 始3
            de 的5 得2 德2
            le 了5 乐4
            liao 了3 料4 聊2
            wo 我3
            ni 你3 呢2
            hao 好3 号4 豪2
            men 们5 门2
            ta 他1 她1 它1
            shuo 说1
            qu 去4 区1
            kai 开1 凯3
            hui 会4 回2 慧4 惠4 辉1
            xin 新1 心1 欣1 信4 鑫1
            yu 雨3 宇3 语3 玉4 与3 鱼2
            zi 子3 字4 自4 紫3 梓3
            han 涵2 寒2 韩2 汉4 含2
            ying 英1 影3 应1 迎2 莹2 颖3
            yi 一1 已3 以3 意4 怡2 依1
            jia 家1 佳1 嘉1 加1 甲3
            tian 天1 田2 甜2 添1
            ke 可3 科1 客4
            jian 见4 间1 件4 建4 剑4 健4
            zai 在4 再4 载3
            si 思1 四4 死3 斯1 丝1
            hou 候4 后4 猴2
            guo 过4 国2 果3 锅1
            zhong 中1 种3 重4 钟1
            qing 情2 清1 请3 轻1 青1 晴2
            qi 气4 起3 七1 期1 其2 琪2
            bai 白2 百3 拜4
            he 和2 河2 喝1 合2 何2 贺4
            lai 来2 赖4
            chong 重+2
            hang 行+2
            xing 行2 星1 兴1 姓4
        """

        /** Word, pinyin, log10 probability: those below -5.5 are not common ([EngineAssets.COMMON_WORD]). */
        const val WORDS = """
            我们 wo'men -3
            你好 ni'hao -3.5
            明天 ming'tian -3.5
            开会 kai'hui -4
            黎明 li'ming -4.5
            李明 li'ming -6
            回家 hui'jia -4
            说话 shuo'hua -4
            英语 ying'yu -4.5
            可以 ke'yi -3.2
            时候 shi'hou -3.8
            以后 yi'hou -3.8
            欣怡 xin'yi -7
            心意 xin'yi -5
            新意 xin'yi -6
            子涵 zi'han -7
            紫涵 zi'han -7.5
            梓涵 zi'han -6.8
            雨涵 yu'han -7
            张伟 zhang'wei -6
            张薇 zhang'wei -7
            李婷 li'ting -6.5
            徐静 xu'jing -7.5
            许婧 xu'jing -7.2
            京华 jing'hua -6
            精华 jing'hua -4.5
            中国 zhong'guo -3.5
            开心 kai'xin -4.2
            开始 kai'shi -3.6
            事情 shi'qing -3.8
            诗情 shi'qing -7
            晴天 qing'tian -5
            青天 qing'tian -6
            好的 hao'de -3.3
            天气 tian'qi -4
            佳琪 jia'qi -7
            嘉琪 jia'qi -7.3
            明白 ming'bai -4
            英明 ying'ming -6.5
            一起 yi'qi -3.5
            一期 yi'qi -6
            再见 zai'jian -4
            意思 yi'si -3.9
            银行 yin'hang -5
            明天见 ming'tian'jian -6
            他说 ta'shuo -4.4
            回来 hui'lai -4.1
            李铭 li'ming -8
        """

        fun syl(r: String) = r.split('\'', ' ').map(Syllables::id).toIntArray()

        fun data(): ByteArray {
            val b = PinyinDataBuilder().unigram(PinyinDataBuilder.UNKNOWN, -9f, 0f)
            val seen = HashSet<String>()
            for (line in CHARS.trimIndent().lines()) {
                val f = line.split(' ')
                val s = Syllables.id(f[0])
                f.drop(1).forEachIndexed { i, ct ->
                    val second = '+' in ct
                    val c = ct.substring(0, 1)
                    val tone = ct.last().digitToInt()
                    if (seen.add(c)) b.unigram(c, -3f - 0.5f * i, 0f)
                    b.entry(c, intArrayOf(s), if (second) -2f else 0f)
                    b.charTone(c.codePointAt(0), s, tone)
                    b.charReading(if (second) ReadingSource.PINLU else ReadingSource.MANDARIN, c.codePointAt(0), s, tone)
                }
            }
            for (line in WORDS.trimIndent().lines()) {
                val (w, r, p) = line.split(' ')
                b.unigram(w, p.toFloat(), 0f).entry(w, syl(r))
            }
            // 一 read yi4 before qi3, as the phrases' table has it
            b.wordTones("一起", syl("yi'qi"), byteArrayOf(4, 3))
            b.bigram("和", "徐静", -1f, 0f).bigram("明天", "开会", -0.5f, 0f).bigram("我们", "明天", -0.8f, 0f)
            b.bigram("开", "心", -0.3f, 0f).bigram("开", "会", -0.5f, 0f)
            return b.build().toByteArray()
        }

        val CASES: List<(Script) -> Unit> = listOf(
            // a word deleted at the end and typed again: another tone asks without judging; the same tone is judged
            { s ->
                s.apply {
                    line("@settings")
                    said("我们明天见许静")
                    back(2)
                    type("xujing")
                    asked("我们明天见^")
                    line("@voiceremember")
                    words()
                    said("和许婧", "我们明天见徐静和许婧")
                    back(2)
                    type("xujing", 1)
                    asked("我们明天见徐静和^")
                    said("。我说好的", "我们明天见徐静和许静。我说好的")
                    back(2)
                    type("haode")
                    asked("我们明天见徐静和许静。我说^")
                    // the anchor not as followed: a window of its own, waiting for the context
                    said("张薇来了", "别的张薇来了")
                    back(3)
                    type("zhangwei")
                    asked("别的^")
                    words()
                }
            },
            // the cursor moved by the context, a stretch cut, a selection typed over, one character typed again
            { s ->
                s.apply {
                    line("@settings")
                    said("明天和许静开会")
                    context("明天和许静", "开会")
                    back(2)
                    type("xujing")
                    asked("明天和^", "开会")
                    // 和 cut: the gap is where it was
                    context("明天", "徐静开会")
                    type("he", 2)
                    asked("明天^", "徐静开会")
                    said("我和张薇说话")
                    context("我和", "说话", "x")
                    type("zhangwei")
                    asked("我和^", "说话")
                    said("李明来了")
                    context("李明", "来了")
                    back()
                    type("ming", 3)
                    asked("李^", "来了")
                    // told once: not again
                    said("李明回来", "李明回来", hinted = true)
                    context("李明", "回来")
                    back()
                    type("ming", 3)
                    asked("李^", "回来")
                    // two characters, only one changed, then all of them
                    said("子涵和欣怡")
                    back(2)
                    type("xinyi", 2)
                    asked("子涵和^")
                    said("子涵和欣怡")
                    context("子涵", "和欣怡")
                    back(2)
                    type("zihan", 1)
                    asked("^", "和欣怡")
                    // the window's first commit reported, then the second asked
                    context("字涵和欣怡", null)
                    back(3)
                    type("he")
                    type("xinyi", 1)
                    line("?voiceputin", "和")
                    asked("字涵和^")
                }
            },
            // what ends the window: a commit not typed, the report or the field not as followed, learning off
            { s ->
                s.apply {
                    line("@settings")
                    said("李婷说好的")
                    back(2)
                    // a Backspace the session takes is not followed
                    type("haode", null)
                    back()
                    type("e", 0)
                    asked("李婷说^")
                    // nor a commit not Chinese
                    said("李婷说好的")
                    back(2)
                    type("haodao", 0)
                    asked("李婷说^")
                    said("李婷说好的")
                    back(2)
                    type("ok ", null, InputMethodCatalog.ENGLISH)
                    asked("李婷说ok ")
                    said("精华在这")
                    back(2)
                    type("zai")
                    line("?voiceputin", "别的")
                    line("?voiceconfirm", "精华在", "-")
                    said("京华在这")
                    context("京华", "在这")
                    back(2)
                    type("jinghua")
                    asked("^在这", "-")
                    line("?voiceconfirm", "-", "在这")
                    said("京华在这")
                    context("京华", "在这")
                    back(2)
                    type("jinghua")
                    asked("^", "在那")
                    said("京华")
                    context("京华", flags = "c")
                    back(2)
                    type("jinghua")
                    asked("^")
                    said("京华")
                    context("京华", learning = false)
                    back(2)
                    type("jinghua")
                    asked("^")
                    said("京华")
                    back(3)
                    type("jinghua")
                    asked("^")
                    said("京华")
                    line("@voiceend")
                    back(2)
                    type("jinghua")
                    asked("^")
                    // a context with nothing before the cursor, said by the editor, and the cursor not found
                    said("京华好")
                    context("", "京华好", "y")
                    context("天", "地")
                    back(1)
                    type("hao")
                    asked("京华^")
                }
            },
            // the nine keys and 双拼 count as typed; 联想 does not
            { s ->
                s.apply {
                    line("@settings")
                    said("明天和许静")
                    back(2)
                    type("985464", 0, InputMethodCatalog.T9)
                    asked("明天和^")
                    said("和许婧", "明天和徐静和许婧")
                    back(2)
                    type("xujy", 0, InputMethodCatalog.SHUANGPIN)
                    asked("明天和徐静和^")
                    said("和李明", "明天和徐静和许婧和李明")
                    back(2)
                    type("limy", 3, InputMethodCatalog.SHUANGPIN)
                    asked("明天和徐静和许婧和^")
                    line("@prediction", "on")
                    line("@settings")
                    said("我们开心")
                    back(2)
                    type("kai")
                    line("e", InputMethodCatalog.PINYIN, "${EngineEvent.PICK}", "0", "1")
                    asked("我们开^")
                }
            },
            // remembered: always put in, asked again at the same place, taken back; the user's words and blocked ones
            { s ->
                s.apply {
                    line("@settings")
                    said("我们和许婧回家")
                    back(4)
                    type("xujing")
                    type("huijia")
                    line("?voiceputin", "徐静")
                    asked("我们和徐静^")
                    said("我们和许婧回家")
                    context("我们和许婧", "回家")
                    back(2)
                    type("xujing", 1)
                    asked("我们和^", "回家")
                    line("@voiceremember")
                    // asked again at the same place: the earlier word goes as this one goes in
                    context("我们和许静", "回家")
                    back(2)
                    type("xujing")
                    asked("我们和^", "回家")
                    line("@voiceremember")
                    words()
                    line("@voiceforget")
                    words()
                    // one added already, typed again where voice left it
                    line("@addword", "李铭", "li'ming")
                    said("李明来了")
                    context("李明", "来了")
                    back(2)
                    type("liming", 1)
                    asked("^", "来了")
                    line("@voiceremember")
                    line("@voiceforget")
                    line("!voicealways", "李铭", "on")
                    said("李明来了")
                    context("李明", "来了")
                    back(2)
                    type("liming", 1)
                    asked("^", "来了")
                    line("!voicealways", "李铭", "off")
                    // a blocked word in it: not asked
                    line("@blockword", "伟", "wei")
                    said("我和张薇说话")
                    context("我和张薇", "说话")
                    back(2)
                    type("zhangwei")
                    asked("我和^", "说话")
                    // learned: typed over and over, then the user's word over the character typed again asked
                    repeat(6) { type("jiaqi", 1) }
                    words()
                    said("家气来了")
                    context("家", "气来了")
                    back(1)
                    type("jia", 1)
                    asked("^", "气来了")
                    words()
                }
            },
            // the user's words offered and put in, n-best lists reranked with and without them
            { s ->
                s.apply {
                    line("@settings")
                    val texts = arrayOf(
                        "明天和许静开会", "许静和许婧", "李明说你好", "精华来了", "子涵，紫涵。", "a许静b", "心意", "许静许静许静", "",
                    )
                    cands(*texts)
                    texts.forEach { pick("我们", it) }
                    nbest()
                    line("@addword", "许婧", "xu'jing")
                    line("@addword", "李铭", "li'ming")
                    line("@addword", "京华", "jing'hua")
                    line("@addword", "梓涵", "zi'han")
                    line("@addword", "新意", "xin'yi")
                    line("@addword", "子含", "zi'han")
                    line("!voicealways", "梓涵", "on")
                    cands(*texts)
                    texts.forEach { pick("我们", it) }
                    pick("", "许静和李明", "许婧")
                    pick("", "李明许静", "李", "子")
                    pick("和", "许静")
                    nbest()
                    // learned ones: past the count asked, and not
                    line("@import", "learned.txt", "# youmo-words 1", "~ 家琪 jia'qi 5.0", "~ 佳期 jia'qi 2.0", "~ 子寒 zi'han 9.0")
                    words()
                    cands("佳琪说好", "嘉琪佳期", "子涵")
                    pick("他说", "佳琪说好")
                    rerank("", "佳琪来了" to -1f, "佳期来了" to -1.2f)
                    line("!clearlearned", "1")
                    cands("佳琪说好")
                }
            },
            // voice's stretches: a word judged on the stretch voice judged; none kept with habits off or learning off
            { s ->
                s.apply {
                    line("@settings")
                    stretches("我们明天", "和许婧开会。")
                    said("我们明天和许婧开会。")
                    context("我们明天和许婧", "开会。")
                    back(2)
                    type("xujing", 1)
                    asked("我们明天和^", "开会。")
                    stretches("", "，", "你好")
                    stretches(*Array(40) { "明天和许婧开会" + "再见".repeat(60) })
                    said("和许婧开会。")
                    back(5)
                    type("xujing", 1)
                    type("kaihui")
                    line("?voiceputin", "许静")
                    asked("和许静^")
                    // learning cleared ends the window
                    said("和许婧")
                    line("!clearrecent", "TEN_MINUTES")
                    back(2)
                    type("xujing", 1)
                    asked("和^")
                    said("和许婧")
                    line("!clearlearned", "0")
                    back(2)
                    type("xujing", 1)
                    asked("和^")
                    stretches("和许婧", "开会")
                    said("和许婧开会")
                    context("和许婧", "开会")
                    back(2)
                    type("xujing", 1)
                    asked("和^", "开会")
                    context("和", "开会", learning = false)
                    stretches("和许婧", "开会")
                    context("和许静", "开会")
                    said("和许婧开会")
                    context("和许婧", "开会")
                    back(2)
                    type("xujing", 1)
                    asked("和^", "开会")
                    line("!habits", "off")
                    stretches("我们", "和许婧")
                    said("我们和许婧")
                    back(2)
                    type("xujing", 1)
                    asked("我们和^")
                    line("!habits", "on")
                    said("我们和许婧")
                    back(2)
                    type("xujing", 1)
                    asked("我们和^")
                    // the switch itself (Engines.useHabits), not the op: turned off, it ends what voice was followed
                    said("我们和许婧")
                    back(2)
                    line("@habits", "off")
                    line("@habits", "on")
                    type("xujing", 1)
                    asked("我们和^")
                }
            },
            // the homophones as a value: their words and the user's own, and picked with after the engine is remade
            { s ->
                s.apply {
                    line("@settings")
                    line("?homophones")
                    line("@addword", "许婧", "xu'jing")
                    line("@addword", "李铭", "li'ming")
                    line("!voicealways", "李铭", "on")
                    line("?homophones")
                    pick("我们", "许静和李明")
                    line("@reopen")
                    line("@addword", "京华", "jing'hua")
                    line("?keptpick", SessionDump.esc("我们"), SessionDump.esc("许静和李明精华"))
                    pick("我们", "许静和李明精华")
                    line("?homophones")
                    line("?keptpick", "", SessionDump.esc("精华来了"), SessionDump.esc("京华"))
                }
            },
        )

        fun Script.nbest() {
            rerank("", "明天和许静开会" to -2.5f, "明天和徐静开会" to -2.75f, "明天，和许静开会。" to -3f, "明天和许静开会" to -9f)
            rerank("我们", "张伟说你好" to -1f, "张薇说你好" to -1.5f, "章伟说你好" to -4f)
            rerank("", "OK，明天见" to -1f, "ok明天见" to -1.25f, "OK明天见" to -1.5f, "明天见" to -2f)
            rerank("", "只有一个" to -1f)
            rerank("", "黎明来了" to -0.5f, "李明来了" to -0.5f, "李铭来了" to -0.75f)
            rerank("和", "许静" to -1f, "徐静" to -1.125f, "许婧" to -1.25f, "需经" to -3f)
            rerank("我们", "李明说你好" to -1f, "黎明说你好" to -1.25f)
            rerank("", "精华来了" to -1f, "京华来了" to -1.5f, "jing华来了" to -1.75f)
            rerank("", "许静，许静。" to -0.5f, "许静许静" to -0.5f)
        }

        // the same-sounding writings and the user's words with 生僻字屏蔽's levels read
        fun levels(s: Script) = s.apply {
            line("@settings")
            line("?voicealike", "精华", "心意", "子涵", "李", "静", "一起", "中国", "明天见", "a", "", "行", "了", "长", "𠀀")
            line("@addword", "徐静", "xu'jing")
            line("@blockword", "许婧", "xu'jing")
            line("?voicealike", "徐静", "许婧", "京华", "晴天")
            line("?voicecands", "许静和许婧")
            line("?voicererank", "", "许静和许婧", "-1.0", "徐静和许婧", "-1.5")
        }
    }
}
