//! Kotlin `PackSeparator`: a pre-0.6.1 theme pack's qwerty.xml given the app's 分词 in its Shift's place while pinyin or
//! 双拼 is typed. Two places of its text changed, every other byte as it was (the writer would not keep its comments), so
//! 0.6.0 reads it as before.
use super::model::*;
use super::pack_layouts::{self, MAX_ALTERNATIVES, MAX_BYTES};
use super::reader;
use crate::engine::env::{Env, Input};
use crate::engine::expand::{self, ExpandedRow, Item};
use crate::kt::{OMap, oget, oput};
use crate::parsed::Parsed;
use crate::theme::blank_keys::Board;
use crate::xml::{self, XmlElement, XmlOffsets};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rewrite {
    Done(String),
    /// Why it is left as it is.
    Kept(String),
}

/// The app's 分词's id, which the keyboard tells it by.
pub const ID: &str = "apostrophe";
const NAME: &str = "fn/separator";
const COMPOSING: &str = "composing";
const TABLE: &str = "table";

// where Shift is and how it looks, so the two in turn fill one place alike
const COPIED: [&str; 7] = ["kind", "width", "rows", "split", "margin", "face", "class"];

type Groups = Vec<Vec<Term>>;

/// A pack's or the app's fragment's text by its id.
pub struct Texts<'a> {
    pub own: &'a dyn Fn(&str) -> Option<String>,
    pub app: &'a dyn Fn(&str) -> Option<String>,
}

/// [text] without its byte-order mark; [app] the app's qwerty. Checked before it is given: it reads, is judged as the
/// original, and each Shift's place shows exactly one of Shift and 分词, as wide.
pub fn add_separator(text: &str, texts: &Texts<'_>, app: &Board) -> Rewrite {
    added(text, texts, app).unwrap_or_else(Rewrite::Kept)
}

fn first(p: &[crate::parsed::Problem]) -> String {
    p.first().map_or("null".into(), |p| p.to_string())
}

fn added(text: &str, texts: &Texts<'_>, app: &Board) -> Result<Rewrite, String> {
    let root = match xml::parse(text, true) {
        Parsed::Ok { value, .. } => value,
        Parsed::Failed(p) => return Err(format!("does not read: {}", first(&p))),
    };
    let layout = match reader::layout_of(&root) {
        Parsed::Ok { value, .. } => value,
        Parsed::Failed(p) => return Err(format!("does not read: {}", first(&p))),
    };
    let fragments = fragments(&layout, texts).ok_or("a fragment it includes does not read")?;
    if let Some(why) = judged(&layout, &fragments, app) {
        return Err(format!("not drawn: {why}"));
    }
    let own: Vec<&Fragment> = fragments.iter().filter(|(id, _)| (texts.own)(id).is_some()).map(|(_, f)| f).collect();
    if let Some(why) = has_separator(rows(&layout).chain(own.iter().flat_map(|f| &f.rows))) {
        return Err(why.into());
    }
    // a Shift in a fragment of its own: not in this file to be given 分词, and one 分词 here would show beside it
    if own.iter().flat_map(|f| &f.rows).flat_map(keys).any(is_shift) {
        return Err("a Shift in a fragment of its own".into());
    }
    let (shifts, separators) = shifts(&root, &layout)?;
    for (i, a) in separators.iter().enumerate() {
        if separators[i + 1..].iter().any(|b| !exclusive(&a.typed, &b.typed)) {
            return Err("two Shifts show together while pinyin is typed".into());
        }
    }
    let rewritten = rewrite(text, separators);
    if rewritten.len() > MAX_BYTES {
        return Err(format!("over {MAX_BYTES} bytes rewritten"));
    }
    checked(rewritten, &layout, &fragments, texts, app, &shifts)
}

fn rows(layout: &Layout) -> impl Iterator<Item = &Row> {
    layout.parts.iter().filter_map(|p| if let Part::Row(r) = p { Some(r) } else { None })
}

fn keys(row: &Row) -> impl Iterator<Item = &Key> {
    row.cells.iter().filter_map(|c| if let Cell::Key(k) = c { Some(k) } else { None })
}

fn judged(layout: &Layout, fragments: &OMap<String, Fragment>, app: &Board) -> Option<String> {
    pack_layouts::judge("qwerty", layout, fragments, Some(&app.layout), &app.fragments, true)
}

struct Placed<'a> {
    at: &'a XmlOffsets,
    shift: Groups,
    separator: Groups,
    // [separator]'s with its row's
    typed: Groups,
}

fn shifts<'a>(root: &'a XmlElement, layout: &Layout) -> Result<(Vec<String>, Vec<Placed<'a>>), String> {
    let row_elements: Vec<&XmlElement> = root.all("row").collect();
    let layout_rows: Vec<&Row> = rows(layout).collect();
    if row_elements.len() != layout_rows.len() {
        return Err("its rows not as read".into());
    }
    let (mut shifts, mut separators) = (Vec::new(), Vec::new());
    for (row_element, row) in row_elements.into_iter().zip(layout_rows) {
        let elements: Vec<&XmlElement> = row_element.all("key").collect();
        let keys: Vec<&Key> = keys(row).collect();
        if elements.len() != keys.len() {
            return Err("its keys not as read".into());
        }
        for (element, key) in elements.into_iter().zip(keys).filter(|(_, k)| is_shift(k)) {
            shifts.push(key.id.clone());
            let of = groups(key.condition.as_ref());
            let (separator, shift) = (separator_groups(&of), shift_groups(&of));
            // a when= of nothing is none, and 分词 alone in its place is no Shift's
            if !separator.is_empty() && shift.is_empty() {
                return Err("Shift shows only while pinyin is typed".into());
            }
            let of_row = groups(row.condition.as_ref());
            // bounded so a file cannot make millions
            if of_row.len() * separator.len() > MAX_ALTERNATIVES {
                return Err(format!("over {MAX_ALTERNATIVES} when= alternatives a Shift's and its row's make"));
            }
            if !separator.is_empty() {
                let at = element.offsets.as_ref().ok_or("its keys not as read")?;
                separators.push(Placed { at, shift, typed: product(&of_row, &separator), separator });
            }
        }
    }
    if shifts.is_empty() {
        return Err("no Shift".into());
    }
    if separators.is_empty() {
        return Err("Shift never shows while pinyin is typed".into());
    }
    Ok((shifts, separators))
}

fn fragments(layout: &Layout, texts: &Texts<'_>) -> Option<OMap<String, Fragment>> {
    let mut out: OMap<String, Fragment> = Vec::new();
    for part in &layout.parts {
        if let Part::Include(i) = part
            && oget(&out, i.src.as_str()).is_none()
        {
            let t = (texts.own)(&i.src).or_else(|| (texts.app)(&i.src))?;
            oput(&mut out, i.src.clone(), reader::fragment(&t).or_null()?);
        }
    }
    Some(out)
}

fn is_shift(key: &Key) -> bool {
    match key.attrs.role.as_deref() {
        Some(role) => role == "shift",
        None => oget(&key.attrs.actions, "send").is_some_and(|s| s == "caps" || s == "caps:lock"),
    }
}

fn is_separator(attrs: &KeyAttrs) -> bool {
    attrs.shortcut.as_deref() == Some(NAME)
}

fn has_separator<'a>(mut rows: impl Iterator<Item = &'a Row>) -> Option<&'static str> {
    rows.find_map(|row| {
        row.cells.iter().find_map(|cell| {
            let id = match cell {
                Cell::Key(k) => Some(k.id.as_str()),
                Cell::Gap(g) => g.id.as_deref(),
                Cell::Slot(s) => s.id.as_deref(),
            };
            if id == Some(ID) {
                return Some("a key apostrophe already");
            }
            let Cell::Key(key) = cell else { return None };
            if is_separator(&key.attrs) || key.variants.iter().any(|v| is_separator(&v.attrs)) {
                return Some("a 分词 already");
            }
            let of = [groups(key.condition.as_ref()), groups(row.condition.as_ref())].concat();
            let typing = of.iter().flatten().any(|t| t.name == COMPOSING && !t.negated);
            let quote = oget(&key.attrs.actions, "send").is_some_and(|s| s == "'");
            (quote && typing).then_some("a ' key while typing already")
        })
    })
}

fn groups(c: Option<&Condition>) -> Groups {
    c.map_or_else(|| vec![Vec::new()], |c| c.any_of.clone())
}

fn term(name: &str, negated: bool) -> Term {
    Term { name: name.into(), values: None, negated }
}

// Kotlin's values are a set
fn same_values(a: Option<&[String]>, b: Option<&[String]>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => a.iter().all(|v| b.contains(v)) && b.iter().all(|v| a.contains(v)),
        _ => false,
    }
}

fn same(a: &Term, b: &Term) -> bool {
    a.name == b.name && a.negated == b.negated && same_values(a.values.as_deref(), b.values.as_deref())
}

fn table(g: &[Term]) -> bool {
    g.iter().any(|t| t.name == TABLE && !t.negated)
}

// `!table` alone, not `!table=wbx`
fn no_table(g: &[Term]) -> bool {
    has(g, &term(TABLE, true))
}

fn has(g: &[Term], t: &Term) -> bool {
    g.iter().any(|x| same(x, t))
}

fn and(g: &[Term], t: Term) -> Vec<Term> {
    let mut out = g.to_vec();
    if !has(g, &t) {
        out.push(t);
    }
    out
}

fn shift_groups(groups: &[Vec<Term>]) -> Groups {
    let mut out = Vec::new();
    for g in groups {
        if table(g) || has(g, &term(COMPOSING, true)) {
            out.push(g.clone());
            continue;
        }
        // `G !composing` would never hold
        if !has(g, &term(COMPOSING, false)) {
            out.push(and(g, term(COMPOSING, true)));
        }
        if !no_table(g) {
            out.push(and(g, term(TABLE, false)));
        }
    }
    out
}

fn separator_groups(groups: &[Vec<Term>]) -> Groups {
    let typed = groups.iter().filter(|g| !table(g) && !has(g, &term(COMPOSING, true)));
    // `composing !table` last, as the app's own qwerty writes it
    typed
        .map(|g| {
            let g: Vec<Term> = g.iter().filter(|t| !same(t, &term(TABLE, true))).cloned().collect();
            let mut g = and(&g, term(COMPOSING, false));
            g.push(term(TABLE, true));
            g
        })
        .collect()
}

fn product(a: &[Vec<Term>], b: &[Vec<Term>]) -> Groups {
    a.iter()
        .flat_map(|x| b.iter().map(|y| x.iter().chain(y.iter().filter(|t| !has(x, t))).cloned().collect()))
        .collect()
}

fn exclusive(a: &[Vec<Term>], b: &[Vec<Term>]) -> bool {
    let against = |t: &Term, u: &Term| same(t, &Term { negated: t.negated, ..u.clone() }) && t.negated != u.negated;
    a.iter().all(|x| b.iter().all(|y| x.iter().any(|t| y.iter().any(|u| against(t, u)))))
}

fn written(groups: Groups) -> String {
    Condition { any_of: groups }.to_string()
}

// from the last back so the offsets before hold
fn rewrite(text: &str, mut placed: Vec<Placed<'_>>) -> String {
    let mut out = text.to_string();
    placed.sort_by_key(|p| std::cmp::Reverse(p.at.from));
    for p in placed {
        let at = p.at;
        out.insert_str(at.to, &(before(text, at.from) + &separator(text, at, p.separator)));
        match at.values.iter().find(|(n, _)| n == "when") {
            Some((_, value)) => out.replace_range(value.clone(), &written(p.shift)),
            None => out.insert_str(at.close, &format!(" when=\"{}\"", written(p.shift))),
        }
    }
    out
}

fn before(text: &str, from: usize) -> String {
    let start = text[..from].rfind(['\n', '\r']).map_or(0, |i| i + 1);
    let indent = &text[start..from];
    if start == 0 || indent.contains(|c| c != ' ' && c != '\t') {
        return " ".into();
    }
    let line = &text[..start];
    let newline = ["\r\n", "\r"].into_iter().find(|n| line.ends_with(n)).unwrap_or("\n");
    format!("{newline}{indent}")
}

fn separator(text: &str, at: &XmlOffsets, when: Groups) -> String {
    let value = |name: &str| at.values.iter().find(|(n, _)| n == name).map(|(_, r)| &text[r.clone()]);
    let copied: String = COPIED.iter().filter_map(|n| value(n).map(|v| format!("{n}=\"{v}\" "))).collect();
    format!(
        "<key id=\"{ID}\" role=\"{ID}\" {copied}label=\"分词\" text-size=\"16\" a11y=\"a11y_key_separator\" send=\"'\" \
         shortcut=\"separator\" when=\"{}\"/>",
        written(when)
    )
}

fn checked(
    rewritten: String,
    original: &Layout,
    original_fragments: &OMap<String, Fragment>,
    texts: &Texts<'_>,
    app: &Board,
    shifts: &[String],
) -> Result<Rewrite, String> {
    let layout = reader::layout(&rewritten).or_null().ok_or("rewritten, does not read")?;
    let fragments = fragments(&layout, texts).ok_or("rewritten, a fragment does not read")?;
    if let Some(why) = judged(&layout, &fragments, app) {
        return Err(format!("rewritten, not drawn: {why}"));
    }
    for (composing, table) in [(false, false), (false, true), (true, false), (true, true)] {
        // what shows is asked, not where: any size does
        let mut env = Env::new(1080.0, 720.0, 2.625);
        env.input = Input {
            ime: Some(if table { TABLE } else { "pinyin" }.into()),
            table: table.then(|| "wbx".into()),
            composing,
            ..Input::default()
        };
        let before = expand::rows(original, original_fragments, &env, None).or_null().ok_or("not drawn as it is")?;
        let after = expand::rows(&layout, &fragments, &env, None).or_null().ok_or("rewritten, not drawn")?;
        if !swapped_alone(&before, &after, if composing && !table { shifts } else { &[] }) {
            return Err("rewritten, a key changes where it is".into());
        }
    }
    // a start after a kill, or a pack of a later one's
    if has_separator(rows(&layout)).is_none() {
        return Err("rewritten, would be rewritten again".into());
    }
    Ok(Rewrite::Done(rewritten))
}

fn swapped_alone(before: &[ExpandedRow], after: &[ExpandedRow], swapped: &[String]) -> bool {
    fn id(i: &Item) -> Option<&str> {
        if let Item::Key(k) = i { Some(&k.key.id) } else { None }
    }
    let alike = |x: &Item, y: &Item| {
        let was = id(x);
        let is = if was.is_some_and(|w| swapped.iter().any(|s| s == w)) { Some(ID) } else { was };
        id(y) == is && x.width() == y.width()
    };
    before.len() == after.len()
        && before
            .iter()
            .zip(after)
            .all(|(b, a)| b.items.len() == a.items.len() && b.items.iter().zip(&a.items).all(|(x, y)| alike(x, y)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(when: &str) -> Groups {
        Condition::parse(when).or_null().unwrap().any_of
    }

    struct Set<'a>(Option<&'a str>, [(&'static str, bool); 3]);

    impl Facts for Set<'_> {
        fn has(&self, name: &str, values: Option<&[String]>) -> bool {
            if name == TABLE {
                return self.0.is_some_and(|t| values.is_none_or(|v| v.iter().any(|v| v == t)));
            }
            self.1.iter().any(|(n, on)| *n == name && *on)
        }
    }

    // Shift's when= and 分词's, each group of Shift's, against every value of what they ask: Shift or 分词 where Shift was,
    // never both, 分词 exactly while pinyin is typed (composing, no table)
    #[test]
    fn the_conditions_split_where_shift_was_and_nowhere_else() {
        let whens = [
            "!table",
            "table",
            "table=wbx",
            "!table=wbx",
            "!composing",
            "composing",
            "landscape, compact",
            "!table landscape, table=wbx",
            "composing !table",
            "!table=wbx compact",
            "table !composing, landscape",
        ];
        for when in std::iter::once(None).chain(whens.map(Some)) {
            let original = when.map_or_else(|| vec![Vec::new()], parse);
            let holds = |g: Groups, f: &Set<'_>| !g.is_empty() && Condition { any_of: g }.holds(f);
            for (table, bits) in [None, Some("wbx"), Some("cj")].into_iter().flat_map(|t| (0..8).map(move |b| (t, b))) {
                let on = |n: i32| bits >> n & 1 != 0;
                let facts = Set(table, [("composing", on(0)), ("landscape", on(1)), ("compact", on(2))]);
                let was = holds(original.clone(), &facts);
                let shift = holds(shift_groups(&original), &facts);
                let typed = holds(separator_groups(&original), &facts);
                let at = format!("when={when:?} table={table:?} bits={bits}");
                assert_eq!(was, shift || typed, "{at}");
                assert!(!(shift && typed), "{at}");
                assert_eq!(was && on(0) && table.is_none(), typed, "{at}");
            }
        }
        // as written: the app's own words
        assert_eq!(written(shift_groups(&parse("!table"))), "!table !composing");
        assert_eq!(written(shift_groups(&parse("!table=wbx"))), "!table=wbx !composing, !table=wbx table");
        assert_eq!(written(separator_groups(&parse("!table=wbx"))), "!table=wbx composing !table");
    }

    // a rewrite that would draw another width, or both at once, or 分词 where Shift was not, is not given
    #[test]
    fn the_check_after_finds_what_would_be_drawn_otherwise() {
        let v060 = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../keyboard-scene/src/commonTest/data/qwerty-060.xml"
        ))
        .unwrap();
        let app = pack_layouts::app_board("qwerty").unwrap();
        let texts = Texts { own: &|_| None, app: &|id| crate::built_in::layout(id).map(Into::into) };
        let original = reader::layout(&v060).or_null().unwrap();
        let check = |t: &str| checked(t.into(), &original, &Vec::new(), &texts, &app, &["shift".into()]);
        let Rewrite::Done(good) = add_separator(&v060, &texts, &app) else { panic!("kept") };
        assert!(check(&good).is_ok());
        for (was, is) in [
            ("width=\"1.5\" label=\"分词\"", "width=\"2\" label=\"分词\""),
            ("when=\"!table !composing\"", "when=\"!table\""),
            ("when=\"composing !table\"", "when=\"!table\""),
        ] {
            assert!(good.contains(was));
            assert!(check(&good.replace(was, is)).is_err(), "{is}");
        }
    }
}
