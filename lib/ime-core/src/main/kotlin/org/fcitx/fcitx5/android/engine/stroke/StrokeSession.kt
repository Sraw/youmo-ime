/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.stroke

import org.fcitx.fcitx5.android.engine.data.NgramModel.Companion.NO_WORD
import org.fcitx.fcitx5.android.engine.lattice.Candidate
import org.fcitx.fcitx5.android.engine.lattice.TextWords
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.HabitRanker
import org.fcitx.fcitx5.android.engine.learn.KeyedRows
import org.fcitx.fcitx5.android.engine.learn.LearnRecord.Commit
import org.fcitx.fcitx5.android.engine.learn.Row
import org.fcitx.fcitx5.android.engine.learn.Word
import org.fcitx.fcitx5.android.engine.learn.control.Why
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Choice
import org.fcitx.fcitx5.android.engine.session.Demotions
import org.fcitx.fcitx5.android.engine.session.FieldJournal
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.session.OfferRules
import org.fcitx.fcitx5.android.engine.session.OfferedWord
import org.fcitx.fcitx5.android.engine.session.Pager
import org.fcitx.fcitx5.android.engine.session.Predictions
import org.fcitx.fcitx5.android.engine.session.Session
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.table.TableHabitOrder
import org.fcitx.fcitx5.android.engine.table.TableLanguage
import org.fcitx.fcitx5.android.engine.table.TableWordOffers

/**
 * 笔画: a character typed by its strokes' kinds ([StrokeKeys]), [StrokeKeys.WILDCARD] for one not known; with
 * [StrokeKeys.SEPARATOR] (分词) a word of 2 to 12, a character's first strokes each. Candidates are [index]'s,
 * the likeliest after the text before first; a pick is learned under the strokes as typed, as a table's code.
 *
 * Remembering a run of characters as a word ([Snapshot.remembered]) is the host's to save: a user word read as
 * [readingOf] says; the session only puts the word in whole.
 */
class StrokeSession(
    /** Null without the strokes' data: nothing found. */
    private val index: StrokeIndex?,
    private val words: StrokeWords?,
    private val language: TableLanguage,
    private val options: Options = Options(),
    /** A word's likeliest pinyin by the dictionary's words in it (zhong'guo), null if none: a remembered word's reading. */
    private val readingOf: (String) -> String? = { null },
    private val now: () -> Long = { 0L },
    /** The words the user added by hand, and a count that moves as they change: typed as the user's own. */
    private val added: Added = Added.NONE,
) : Session {

    class Added(val changes: () -> Int, val texts: () -> Collection<String>) {
        companion object {
            val NONE = Added({ 0 }) { emptyList() }
        }
    }

    data class Options(
        val pageSize: Int = 5,
        /** 调频: the strokes' candidates by use, as a table's 重码. */
        val orderByUse: Boolean = true,
        /** 记住逐字打出的词. */
        val offerWords: Boolean = true,
        val spacePicksPrediction: Boolean = false,
    )

    private class Found(val text: String, val partial: Boolean = false)

    private val pattern = StringBuilder()
    private var foundTexts: List<String> = emptyList()

    // the texts kept beside: each snapshot shows them
    private var found: List<Found> = emptyList()
        set(value) {
            field = value
            foundTexts = value.map { it.text }
        }
    private var ranks: Map<String, HabitRanker.Ranked<Int>> = emptyMap()
    private val pager = Pager(options.pageSize)
    private val habits get() = language.habits

    // the sentence model's working arrays, for the many texts a key scores
    private val scratch = TextWords.Scratch()

    override var learning = true

    private val predictions = Predictions(
        language.predictor, language.words, language.user, language.block, language.forgotten,
        habits = language.habits, simplify = language.simplify,
    ) { learning }

    private val journal = FieldJournal({ habits }, language.simplify)

    private val offers = TableWordOffers(boundaries = { language.words.boundaries(it) }, codeOf = ::offeredReading)

    // when the 联想 shown came, and whether a space just took one: 空格上屏联想词 as a table has it
    private var predictionsAt = 0L
    private var spacePicked = false

    private val composing get() = pattern.isNotEmpty()

    override fun reads(c: Char): Boolean =
        StrokeKeys.isScreenKey(c) || c in Strokes.KEYS ||
            composing && (c == StrokeKeys.WILDCARD || c == StrokeKeys.SEPARATOR) ||
            c == ' ' && spaceTakes()

    override fun apply(action: Action): Snapshot {
        if (action is Action.OfferShown) {
            offers.shown(action.id)
            return marked(snapshot()).copy(wordOffer = offers.offer)
        }
        if (action is Action.Remember) return marked(remember(action))
        if (action is Action.Unremember) return marked(snapshot())
        val was = offeredTexts()
        val verified = journal.journal.verified
        val s = if (spacePicks(action)) {
            journal.before(action, learning)
            pickPrediction(0).also { spacePicked = true }
        } else {
            spacePicked = false
            journal.before(action, learning)
            act(action)
        }
        if (options.spacePicksPrediction && predictions.offered.isNotEmpty() && offeredTexts() != was) predictionsAt = now()
        offers.followed(action, s, verified, composing)
        val due = s.commit.isNotEmpty() && !composing && s.handled && options.offerWords && learning && habits.learns
        return marked(if (due) s.copy(wordOffer = offers.offer()) else s)
    }

    private fun spacePicks(action: Action): Boolean =
        action is Action.Key && action.char == ' ' && spaceTakes() && now() - predictionsAt >= SPACE_PICK_AFTER_MS

    private fun act(action: Action): Snapshot = when (action) {
        is Action.Key -> key(action.char)
        Action.Backspace -> backspace()
        is Action.Select -> select(action.index)
        is Action.Pick -> pick(action.index)
        Action.NextPage -> turn(pager.page + 1)
        Action.PreviousPage -> turn(pager.page - 1)
        Action.CommitRaw -> commitRaw()
        is Action.Context -> context(action)
        Action.Reset -> reset()
        Action.DropPredictions -> unoffer()
        is Action.Forget -> pressed(action.index, Offer.FORGET)
        is Action.Block -> pressed(action.index, Offer.BLOCK)
        is Action.Pin -> pin(action.index, on = true)
        is Action.Unpin -> pin(action.index, on = false)
        is Action.Demote -> demote(action.index, action.on)
        is Action.Cursor, is Action.Step -> snapshot(handled = composing)
        is Action.Ink, is Action.Glide, is Action.Stroke, is Action.Syllable, is Action.Letter, is Action.NineKey, Action.LookUp,
        is Action.Remember, is Action.Unremember, is Action.OfferShown, is Action.Shown -> snapshot()
    }

    private fun backspace(): Snapshot = if (composing) {
        pattern.setLength(pattern.length - 1)
        update()
    } else {
        journal.backspace()
        predictions.deleted()
        unoffer(handled = false)
    }

    private fun select(index: Int): Snapshot = pager.at(index).let { if (it >= 0) pick(it) else snapshot(handled = composing) }

    // the strokes as shown (一丨): what Enter puts in, as a table's code
    private fun commitRaw(): Snapshot = if (composing) shownPattern().let { clear(); snapshot(commit = it) } else unoffer(handled = false)

    private fun context(action: Action.Context): Snapshot {
        predictions.learnFrom(action)
        predictions.goOnFrom(action.before)
        predictions.lastEntry = null
        clear()
        predictions.unoffer()
        return snapshot()
    }

    private fun reset(): Snapshot {
        if (!composing) predictions.forgetBefore()
        clear()
        predictions.unoffer()
        return snapshot()
    }

    private fun key(c: Char): Snapshot {
        val typed = when {
            c == StrokeKeys.CLEAR -> return if (composing) act(Action.Reset) else snapshot()
            StrokeKeys.isScreenKey(c) -> StrokeKeys.patternChar(c)!!
            c in Strokes.KEYS || composing && (c == StrokeKeys.WILDCARD || c == StrokeKeys.SEPARATOR) -> c
            else -> null
        }
        if (typed == null) return ended(c)
        if (!composing && typed == StrokeKeys.WILDCARD) return idleCommit("*")
        if (!composing && typed == StrokeKeys.SEPARATOR) return idleCommit(IDLE_SPLIT)
        // a second 分词 in a row, or a fifth character: nothing to split
        if (typed == StrokeKeys.SEPARATOR && (pattern.last() == StrokeKeys.SEPARATOR || parts().size >= StrokeWords.MAX_LENGTH)) return snapshot()
        predictions.unoffer()
        pattern.append(typed)
        return update()
    }

    // 、 and * where nothing is typed: the keys' faces then, put in as any punctuation
    private fun idleCommit(text: String): Snapshot {
        predictions.unoffer()
        predictions.wrote(text, null)
        journal.committed(text, null, learning)
        pager.reset()
        return snapshot(commit = text)
    }

    // a key no stroke: the first candidate goes in before it, as a table's code; each part's after a partial pick,
    // and strokes that find nothing dropped, or the key would land before them
    private fun ended(c: Char): Snapshot {
        val put = if (!composing) unoffer() else {
            val commit = StringBuilder()
            while (composing && found.isNotEmpty()) commit.append(pick(0, predict = false).commit)
            if (composing) clear()
            snapshot(commit = commit.toString())
        }
        journal.unverify()
        predictions.wrote(c.toString(), null)
        return put.copy(handled = false)
    }

    private fun parts(): List<String> = pattern.split(StrokeKeys.SEPARATOR)

    private fun wild() = StrokeKeys.WILDCARD in pattern

    private fun code() = Code(language.kind, pattern.toString())

    private fun update(): Snapshot {
        pager.reset()
        ranks = emptyMap()
        found = if (!composing) emptyList() else if (StrokeKeys.SEPARATOR in pattern) wordsFound() else charsFound(pattern.toString())
        return snapshot()
    }

    private fun previous(): Pair<Int, Int> = TextWords.previous(language.words.lastTwo(predictions.context))

    private fun allowed(code: Code): (String) -> Boolean {
        val blocked = language.blockedUnder(code)
        return { text -> text !in blocked && !language.held(text) }
    }

    // [ordered] false after words, whose ranks these would replace (调频 is the words' under a 分词 code)
    private fun charsFound(p: String, ordered: Boolean = true): List<Found> {
        val index = index ?: return emptyList()
        val ok = allowed(code())
        val all = index.chars(p).take(MAX_LOOKED).filter(ok).take(MAX_FOUND).toList()
        val (prev2, prev) = previous()
        val head = all.take(RERANKED)
        val top = if (prev == NO_WORD && prev2 == NO_WORD) head else {
            // held back as the index holds them, or the text before undoes it
            head.byScore { language.words.logProb(it, prev2, prev, scratch) - if (index.heldBack(it, p)) StrokeIndex.ALT_PENALTY else 0f }
        }
        val listed = withWhole(top + all.drop(RERANKED), index.whole(p, WHOLE_PLACES.size + 1).filter(ok))
        return (if (ordered) byHabit(listed) else listed).map(::Found)
    }

    // a character of just these strokes is wanted now, not after more of its kin: into the first free of
    // [WHOLE_PLACES], one already in the first places kept where it is, not pushed down by the next
    private fun withWhole(texts: List<String>, whole: List<String>): List<String> {
        val head = arrayOfNulls<String>(WHOLE_PLACES.last() + 1)
        for (w in whole) texts.indexOf(w).takeIf { it in head.indices }?.let { head[it] = w }
        val lifted = whole.filter { it !in head }.iterator()
        for (at in WHOLE_PLACES) if (head[at] == null && lifted.hasNext()) head[at] = lifted.next()
        val rest = texts.filter { it !in head }.iterator()
        for (at in head.indices) if (head[at] == null && rest.hasNext()) head[at] = rest.next()
        return head.filterNotNull() + rest.asSequence()
    }

    // each score worked out once, not at every comparison of the sort
    private inline fun List<String>.byScore(score: (String) -> Float): List<String> {
        val scores = FloatArray(size)
        for (i in indices) scores[i] = score(this[i])
        return indices.sortedWith(Comparator { a, b -> scores[b].compareTo(scores[a]) }).map { this[it] }
    }

    // 调频 and pins under the strokes as typed; none under a wildcard, no code of the character
    private fun byHabit(texts: List<String>): List<String> {
        val h = habits
        if (wild() || texts.isEmpty()) return texts
        val code = code()
        var order = IntArray(texts.size) { it }
        if (options.orderByUse) {
            TableHabitOrder.order(h, orderByUse = true, code, order, minOf(texts.size, RERANKED), own = { true }, text = texts::get)?.let { (placed, r) ->
                order = placed
                ranks = r
            }
        }
        val pinned = h.pinned(code)?.text
        order = TableHabitOrder.pinnedFirst(order, pinned, texts::get)
        val listed = order.map(texts::get)
        val demoted = h.demoted(code).mapTo(HashSet()) { it.text }
        if (demoted.isEmpty()) return listed
        return Demotions.place(listed, 0, options.pageSize, { it != pinned && language.simplify(it) in demoted })
    }

    private fun wordsFound(): List<Found> {
        val parts = parts()
        // not waited for till its buckets are made (seconds on a phone): characters till then
        val index = words?.takeIf { it.ready() }
        // a word blocked in pinyin is no word here either, as a table has the dictionary's
        val ok = allowed(code()).let { a -> { t: String -> a(t) && language.user?.blocksText(t) != true } }
        var listed = emptyList<Found>()
        if (index != null && parts.size >= StrokeWords.MIN_LENGTH) {
            // what was put in whole by its look before, however many strokes each character had then, first
            val typed = habits.typedWhole(parts.size).filter { index.matches(it, parts) && ok(it) }
            // the user's typed most first, a few ahead of the dictionary's: pinyin's made words are many
            val mine = ownWords(parts.size).filter { index.matches(it, parts) && ok(it) }
            val dictionary = index.find(parts).filter(ok).take(MAX_FOUND).toList()
            val (prev2, prev) = previous()
            val top = dictionary.take(RERANKED).let { d -> if (prev == NO_WORD && prev2 == NO_WORD) d else d.byScore { language.words.logProb(it, prev2, prev, scratch) } }
            val texts = LinkedHashSet<String>(typed.take(TYPED_FIRST))
            texts += mine.take(OWN_FIRST)
            texts += top
            texts += typed.drop(TYPED_FIRST)
            texts += mine.drop(OWN_FIRST)
            texts += dictionary.drop(RERANKED)
            // past a full list they would never be turned to; past the buckets' length the splits are too many to weigh
            if (dictionary.size < MAX_FOUND && parts.size <= StrokeWords.BUCKETED) texts += composed(parts, index, texts, ok)
            // one pinned or picked here stays, wherever the sentence model now puts it
            texts += (habits.used(code()).map { it.text } + listOfNotNull(habits.pinned(code())?.text))
                .filter { it !in texts && index.matches(it, parts) && ok(it) }
            listed = byHabit(texts.toList()).map(::Found)
        }
        // then the first character alone, the rest still typed after it: a word the user wants may be none of these
        val first = parts.first()
        return if (first.isEmpty()) listed else listed + charsFound(first, ordered = listed.isEmpty()).map { Found(it.text, partial = true) }
    }

    // what the dictionary has not whole (能不能): a character or word, then a word or character, as the sentence model
    // likes them after the text before; after the dictionary's, so its words keep their places
    private fun composed(parts: List<String>, byParts: StrokeWords, have: Set<String>, ok: (String) -> Boolean): List<String> {
        val charIndex = this.index
        if (charIndex == null || parts.any { it.isEmpty() || it[0] == StrokeKeys.WILDCARD }) return emptyList()
        val (prev2, prev) = previous()
        val user = language.user
        fun side(p: List<String>, n: Int): List<String> =
            (if (p.size == 1) charIndex.chars(p[0]).take(COMPOSED_LOOKED) else byParts.find(p, COMPOSED_LOOKED))
                .filter { !language.held(it) && user?.blocksText(it) != true }.take(n).toList()
        // first found first among equals, as the sort is stable
        val scored = LinkedHashMap<String, Float>()
        for (at in 1 until parts.size) {
            val right = side(parts.subList(at, parts.size), COMPOSED_RIGHT)
            if (right.isEmpty()) continue
            for (l in side(parts.subList(0, at), COMPOSED_LEFT)) for (r in right) {
                val text = l + r
                if (text !in have && text !in scored && ok(text)) scored[text] = language.words.logProb(text, prev2, prev, scratch)
            }
        }
        return scored.keys.toList().byScore { scored.getValue(it) }.take(COMPOSED_MAX)
    }

    // the user's words of [n] characters, most typed first, then those added by hand: sorted as the model's words or
    // the added ones change, a length at its first use; a count alone moving doesn't bump the model's changes, so the
    // order may lag the counts till then
    private fun ownWords(n: Int): List<String> {
        val user = language.user ?: return emptyList()
        if (ownAt != user.changes || addedAt != added.changes()) {
            ownAt = user.changes
            addedAt = added.changes()
            ownBy.fill(null)
        }
        // strokes are of the BMP's characters alone: a word of another plane is none here
        fun fits(text: String) = text.length == n && text.none(Char::isSurrogate)
        return ownBy[n] ?: (
            user.ownWords().filter { (e, _) -> fits(e.text) }.sortedByDescending { it.second }.map { it.first.text } +
                added.texts().filter(::fits)
            ).distinct().also { ownBy[n] = it }
    }

    private var ownAt = 0
    private var addedAt = 0
    private val ownBy = arrayOfNulls<List<String>>(StrokeWords.MAX_LENGTH + 1)

    private fun shownPattern(): String = buildString {
        for (c in pattern) append(
            when (c) {
                StrokeKeys.WILDCARD -> SHOWN_WILDCARD
                StrokeKeys.SEPARATOR -> StrokeKeys.SEPARATOR
                else -> Strokes.SHOWN[Strokes.KEYS.indexOf(c)]
            },
        )
    }

    private fun pick(i: Int, predict: Boolean = true): Snapshot {
        if (!composing) return pickPrediction(i)
        val item = found.getOrNull(i) ?: return snapshot(handled = true)
        val typed = pattern.toString()
        val first = found.first().text
        // a first part's character is not learned under its strokes: its place here, after the words, is not its place there
        val commit = learn(item.text, typed.takeUnless { item.partial }, if (i == 0) Row.HOW_FIRST else Row.HOW_PICKED, first)
        val entry = language.entryOf(item.text)
        journal.committed(item.text, commit, learning)
        predictions.wrote(item.text, entry)
        // a character of the first part, its rest left typed; none left (p' and its 人): a pick as any other
        val cut = typed.indexOf(StrokeKeys.SEPARATOR)
        if (item.partial && cut < typed.length - 1) {
            pattern.delete(0, cut + 1)
            update()
            return snapshot(commit = item.text)
        }
        clear()
        if (predict) predictions.predict()
        return snapshot(commit = item.text)
    }

    private fun learn(text: String, keys: String?, how: Char, first: String): Commit? {
        val h = habits
        if (!learning || !h.learns) return null
        val picks = if (keys == null || StrokeKeys.WILDCARD in keys) emptyList() else listOf(KeyedRows.Pick(keys, text, how, first))
        return h.record(KeyedRows.of(language.kind, picks, listOf(Word(language.simplify(text), "")), predictions.wordBefore()))
    }

    private fun pickPrediction(i: Int): Snapshot {
        val text = predictions.pick(i) ?: return snapshot(handled = predictions.offered.isNotEmpty())
        journal.committed(text, predictions.picked, learning)
        pager.reset()
        return snapshot(commit = text)
    }

    override fun candidates(from: Int, count: Int): List<Choice> {
        val all = shown()
        return all.subList(minOf(from, all.size), minOf(from + count, all.size)).map { Choice(it) }
    }

    override fun offers(index: Int): Set<Offer> {
        if (!composing) return predictions.offers(index)
        val item = found.getOrNull(index) ?: return emptySet()
        val keeps = habits.learns && !wild() && !item.partial
        return OfferRules.offers(
            learning,
            forgets = { ranks[item.text]?.let { it.uses > 0 } == true },
            pins = { keeps },
            pinned = { habits.pinned(code())?.text == item.text },
            blocks = { keeps },
            firstPage = index < options.pageSize,
            demoted = { demoted(item.text) },
        )
    }

    // as a pick's row has it (simplified), so the pick lifts it
    private fun demoted(text: String) = language.simplify(text) in habits.demoted(code()).mapTo(HashSet()) { it.text }

    override fun why(index: Int): Why? {
        if (!composing) return predictions.why(index)
        val item = found.getOrNull(index)?.takeUnless { wild() || it.partial } ?: return null
        return TableHabitOrder.why(habits, code(), item.text, ranks[item.text], demoted = demoted(item.text))
    }

    override fun passedOn() {
        journal.passedOn()
        predictions.forgetBefore()
    }

    override val rereads get() = true

    override fun reread(): Snapshot? {
        if (composing) update() else predictions.reread(pager)
        return snapshot()
    }

    private fun pressed(i: Int, offer: Offer): Snapshot {
        if (!composing) {
            if (predictions.press(i, offer)) pager.reset()
            return snapshot()
        }
        val item = found.getOrNull(i)
        if (item == null || offer !in offers(i)) return snapshot()
        val code = code()
        if (offer == Offer.FORGET) {
            habits.forgetUnder(code, item.text)
        } else {
            // the block wins: a pin of it would show it all the same
            if (habits.pinned(code)?.text == item.text) habits.pin(code, item.text, "", on = false)
            habits.blockUnder(code, item.text, on = true)
        }
        return keptPage()
    }

    private fun pin(i: Int, on: Boolean): Snapshot {
        val item = found.getOrNull(i)
        if (!composing || item == null || (if (on) Offer.PIN else Offer.UNPIN) !in offers(i)) return snapshot()
        val code = code()
        // a demotion is filed by the simplified text, which the pin of a converted form (臺) does not name
        val simplified = language.simplify(item.text)
        if (on && simplified != item.text && demoted(item.text)) habits.demote(code, simplified, "", on = false)
        habits.pin(code, item.text, "", on)
        return update()
    }

    private fun demote(i: Int, on: Boolean): Snapshot {
        val item = found.getOrNull(i)
        if (!composing || item == null || (if (on) Offer.DEMOTE else Offer.UNDEMOTE) !in offers(i)) return snapshot()
        habits.demote(code(), language.simplify(item.text), "", on)
        return keptPage()
    }

    private fun keptPage(): Snapshot {
        val page = pager.page
        update()
        pager.keep(page, found.size)
        return snapshot()
    }

    // the run's words offered under their pinyin, which a user word needs; none the dictionary or the user has
    private fun offeredReading(text: String): String? {
        val user = language.user
        // a blocked word too: saving it would unblock it
        if (language.words.id(text) != NO_WORD || user?.hasText(text) == true || user?.blocksText(text) == true) return null
        return readingOf(text)
    }

    // the offer's word tapped: the characters typed for it taken back and it put in whole; saved by the host. No
    // 联想 after, as the sessions are made anew for the word
    private fun remember(action: Action.Remember): Snapshot {
        val word = offers.offer?.takeIf { it.id == action.id }?.words?.getOrNull(action.index)
        offers.end()
        if (word == null || !learning || composing) return snapshot()
        val n = word.text.codePointCount(0, word.text.length)
        if (journal.lastWhole(n)?.joinToString("") != language.simplify(word.text) || !action.before.endsWith(word.text)) return snapshot()
        // nothing recorded for it: the host saves the word and its 撤销 takes that back alone
        journal.merge(n, word.text, null)
        predictions.unoffer()
        pager.reset()
        return snapshot(commit = word.text).copy(deleteBefore = n, remembered = OfferedWord(word.text, word.code))
    }

    private fun spaceTakes() = options.spacePicksPrediction && !composing && predictions.offered.isNotEmpty() && !spacePicked

    // the bar draws as first what a space takes; in its first moments a space is still a space
    private fun marked(s: Snapshot): Snapshot {
        if (!options.spacePicksPrediction || composing || predictions.offered.isEmpty()) return s
        val takes = spaceTakes()
        return s.copy(spacePicks = if (takes) 0 else -1, spaceMarks = true, spacePicksIn = if (takes) maxOf(0L, predictionsAt + SPACE_PICK_AFTER_MS - now()) else 0L)
    }

    private var offeredFrom: List<Candidate> = emptyList()
    private var offeredShown: List<String> = emptyList()

    // read again only when the offer is another: each snapshot and key reads it
    private fun offeredTexts(): List<String> {
        val o = predictions.offered
        if (o !== offeredFrom) {
            offeredFrom = o
            offeredShown = o.map { it.text }
        }
        return offeredShown
    }

    private fun unoffer(handled: Boolean = true): Snapshot {
        predictions.unoffer()
        pager.reset()
        return snapshot(handled = handled)
    }

    private fun clear() {
        pattern.setLength(0)
        found = emptyList()
        ranks = emptyMap()
        pager.reset()
    }

    private fun turn(to: Int): Snapshot = if (pager.turn(to, shown().size)) snapshot() else snapshot(handled = composing)

    private fun shown(): List<String> = if (composing) foundTexts else offeredTexts()

    private fun snapshot(commit: String = "", handled: Boolean = true): Snapshot {
        val all = shown()
        val predicting = !composing && predictions.offered.isNotEmpty()
        return Snapshot(
            commit = commit,
            preedit = shownPattern(),
            candidates = pager.of(all),
            page = pager.page,
            hasPreviousPage = pager.hasPrevious,
            hasNextPage = pager.hasNext(all.size),
            handled = handled,
            predicting = predicting,
            actionable = predicting || composing,
            total = all.size,
            first = pager.from,
        )
    }

    companion object {
        /** What an idle 分词 puts in: its face then. */
        const val IDLE_SPLIT = "、"

        const val SHOWN_WILDCARD = '＊'

        // how many candidates a pattern gathers: pages past these are seldom turned to
        private const val MAX_FOUND = 300

        // the first ones the text before reorders, the rest as the frequencies have them
        private const val RERANKED = 64

        // the characters a pattern looks through: past the likeliest so many, 生僻字屏蔽 holding most back walks the table
        private const val MAX_LOOKED = 3000

        private const val OWN_FIRST = 2

        // a pattern of a stroke a character matches many: the most used lead, the rest wait for the dictionary's best
        private const val TYPED_FIRST = 4

        // a word made of two: the first part's likeliest few, each with the rest's likeliest many, at most so many kept
        private const val COMPOSED_LEFT = 8
        private const val COMPOSED_RIGHT = 64
        private const val COMPOSED_MAX = 10

        // each side's walk: composing runs where the dictionary found few, often after its own walk to the full
        private const val COMPOSED_LOOKED = 5_000

        // where a character of just the strokes typed goes, if not already above
        private val WHOLE_PLACES = intArrayOf(1, 2)

        private const val SPACE_PICK_AFTER_MS = 300L
    }
}
