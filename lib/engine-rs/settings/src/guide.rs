//! What opening the app shows (Kotlin: ime-core `guide.GuidePolicy`, `GuideState`, `GuideOpening`, `GuidePage`,
//! `Intro`): the full guide, the version intros, the system's two steps, or nothing.

pub mod intros;

/// `GuideState`: [intro_seen] the newest intro shown, "" none, None not judged yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuideState {
    pub intro_seen: Option<String>,
    pub intro_never: bool,
    pub guide_pending: bool,
    pub guide_step: String,
}

impl GuideState {
    /// `GuideState.hadData`: [first_run] None where never stored.
    pub fn had_data(first_run: Option<bool>, engine_dir: bool, packs: bool) -> bool {
        first_run == Some(false) || engine_dir || packs
    }

    /// `GuideState.classify`: a fresh install takes the full guide and has seen up to [newest_intro]; an upgrade sees every intro.
    pub fn classify(had_data: bool, newest_intro: &str) -> GuideState {
        if had_data {
            GuideState {
                intro_seen: Some(String::new()),
                intro_never: false,
                guide_pending: false,
                guide_step: String::new(),
            }
        } else {
            GuideState {
                intro_seen: Some(newest_intro.to_string()),
                intro_never: false,
                guide_pending: true,
                guide_step: String::new(),
            }
        }
    }
}

/// `GuidePage`: [or_else] is shown in its place to whom it is not for; whom it is for, the caller's [GuidePage::shown_to] says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuidePage {
    pub id: String,
    /// `GuideFeature`'s name; "EVERYONE" for all.
    pub feature: String,
    pub or_else: Option<Box<GuidePage>>,
}

impl GuidePage {
    /// This page or what stands in for it, by [available] (`GuideFeature.availableTo` of the user's input methods).
    pub fn shown_to(&self, available: &dyn Fn(&str) -> bool) -> Option<GuidePage> {
        if self.feature == "EVERYONE" || available(&self.feature) {
            Some(self.clone())
        } else {
            self.or_else.as_ref().and_then(|p| p.shown_to(available))
        }
    }

    /// Its id and those that may stand in for it, in order.
    pub fn ids(&self) -> Vec<String> {
        let mut out = vec![self.id.clone()];
        let mut at = &self.or_else;
        while let Some(p) = at {
            out.push(p.id.clone());
            at = &p.or_else;
        }
        out
    }
}

/// `Intro`: a version's intro, [version] as `intro_seen` holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Intro {
    pub version: String,
    pub pages: Vec<GuidePage>,
}

/// `GuidePolicy.Entry`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Launcher,
    PackGate,
    KeyboardRoute,
}

/// `GuidePolicy.Shown`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    pub id: String,
    pub version: Option<String>,
}

/// `GuidePolicy.Decision`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    Full { start_at: String },
    Intro { pages: Vec<Shown>, system: bool, newest: String },
    SystemOnly { seen: Option<String> },
    None { seen: Option<String>, by_skip: bool },
}

pub const WELCOME: &str = "welcome";
pub const ENABLE: &str = "enable";
pub const SELECT: &str = "select";
pub const PACK: &str = "pack";
pub const IMS: &str = "ims";
pub const FEATURE: &str = "f:";
pub const SETUP: [&str; 5] = [WELCOME, ENABLE, SELECT, PACK, IMS];
pub const CAP: usize = 6;

/// `GuidePolicy.pages`: the setup's, then each feature page and what stands in for it.
pub fn pages(guide: &[GuidePage]) -> Vec<String> {
    let mut all: Vec<String> = SETUP.iter().map(|s| s.to_string()).collect();
    all.extend(guide.iter().flat_map(GuidePage::ids).map(|id| format!("{FEATURE}{id}")));
    all
}

/// `GuidePolicy.decide`: [intros] old to new, already shown to this user.
pub fn decide(
    state: &GuideState,
    enabled: bool,
    selected: bool,
    skipped_this_process: bool,
    intros: &[Intro],
    entry: Entry,
    guide: &[GuidePage],
) -> Decision {
    let system = (!enabled || !selected) && !skipped_this_process;
    match entry {
        Entry::KeyboardRoute => Decision::None { seen: None, by_skip: false },
        Entry::PackGate if state.guide_pending => Decision::Full { start_at: PACK.to_string() },
        Entry::PackGate => Decision::None { seen: None, by_skip: false },
        Entry::Launcher if state.guide_pending => {
            if skipped_this_process {
                Decision::None { seen: None, by_skip: true }
            } else {
                Decision::Full { start_at: start_at(&state.guide_step, enabled, selected, guide) }
            }
        }
        Entry::Launcher => {
            let seen = state.intro_seen.clone().filter(|_| !state.intro_never);
            let pages = seen.as_deref().map(|s| unseen(intros, s, CAP)).unwrap_or_default();
            let newest = intros.last().map(|i| i.version.clone());
            if !pages.is_empty() && skipped_this_process {
                return Decision::None { seen: None, by_skip: true };
            }
            if let (false, Some(newest)) = (pages.is_empty(), &newest) {
                return Decision::Intro { pages, system, newest: newest.clone() };
            }
            // none left for this user: seen, so not judged again at each opening
            let mark = newest.filter(|_| seen.as_deref().is_some_and(|s| !later_than(intros, s).is_empty()));
            if system {
                Decision::SystemOnly { seen: mark }
            } else {
                Decision::None { seen: mark, by_skip: skipped_this_process && (!enabled || !selected) }
            }
        }
    }
}

/// `GuidePolicy.mayShowIntro`.
pub fn may_show_intro(state: &GuideState, entry: Entry, intros: &[Intro]) -> bool {
    entry == Entry::Launcher
        && !state.guide_pending
        && !state.intro_never
        && state.intro_seen.as_deref().is_some_and(|s| !later_than(intros, s).is_empty())
}

// an id this version does not know (a downgrade, a newer backup) is taken as all seen
fn later_than<'a>(intros: &'a [Intro], seen: &str) -> &'a [Intro] {
    if seen.is_empty() {
        return intros;
    }
    match intros.iter().position(|i| i.version == seen) {
        Some(at) => &intros[at + 1..],
        None => &[],
    }
}

/// `GuidePolicy.unseen`: the pages of the intros after [seen], newest version first, at most [cap].
pub fn unseen(intros: &[Intro], seen: &str, cap: usize) -> Vec<Shown> {
    let pages: Vec<(&str, &str)> = later_than(intros, seen)
        .iter()
        .rev()
        .flat_map(|i| i.pages.iter().map(move |p| (i.version.as_str(), p.id.as_str())))
        .take(cap)
        .collect();
    let mut versions: Vec<&str> = pages.iter().map(|p| p.0).collect();
    versions.dedup();
    let several = versions.len() > 1;
    pages.into_iter().map(|(v, id)| Shown { id: id.to_string(), version: several.then(|| v.to_string()) }).collect()
}

/// `GuidePolicy.startAt`.
pub fn start_at(step: &str, enabled: bool, selected: bool, guide: &[GuidePage]) -> String {
    let all = pages(guide);
    let undone = if !enabled {
        Some(ENABLE)
    } else if !selected {
        Some(SELECT)
    } else {
        None
    };
    let left = if step.is_empty() { WELCOME } else { step };
    let index = |id: &str| all.iter().position(|p| p == id);
    if index(left).is_none() {
        return undone
            .map(String::from)
            .unwrap_or_else(|| all.get(SETUP.len()).cloned().unwrap_or_else(|| IMS.to_string()));
    }
    match undone {
        Some(u) if index(u) < index(left) => u.to_string(),
        _ => left.to_string(),
    }
}

/// `GuidePolicy.landOn`: where [page] lands among the [shown] pages: it, else the next one shown.
/// -1 where [shown] is empty, as Kotlin's `lastIndex`.
pub fn land_on(page: &str, shown: &[String], guide: &[GuidePage]) -> i64 {
    if let Some(i) = shown.iter().position(|p| p == page) {
        return i as i64;
    }
    let all = pages(guide);
    let index = |id: &str| all.iter().position(|p| p == id).map_or(-1, |i| i as i64);
    let at = index(page);
    shown.iter().position(|p| index(p) > at).map_or(shown.len() as i64 - 1, |i| i as i64)
}

/// `GuideOpening`: told the settings activity's lifecycle, when to ask [decide].
#[derive(Clone, Debug)]
pub struct GuideOpening {
    entry: Entry,
    decide_at_resume: bool,
    away: bool,
    opening: bool,
}

impl GuideOpening {
    /// [decide]: what a recreated one restores, None for a new one.
    pub fn new(entry: Entry, decide: Option<bool>) -> Self {
        GuideOpening { entry, decide_at_resume: decide.unwrap_or(true), away: false, opening: false }
    }

    pub fn resumed(&mut self) -> Option<Entry> {
        self.opening = false;
        // a leave that ended without a stop (a translucent page, a permission's dialog) was no leave
        self.away = false;
        if !self.decide_at_resume {
            return None;
        }
        self.decide_at_resume = false;
        Some(std::mem::replace(&mut self.entry, Entry::Launcher))
    }

    pub fn restarted(&mut self) {
        if self.away {
            self.decide_at_resume = true;
        }
    }

    pub fn user_left(&mut self) -> &'static str {
        if !self.opening {
            self.away = true;
        }
        if self.opening { "page opened" } else { "left" }
    }

    pub fn paused(&self, changing_configurations: bool) -> Option<&'static str> {
        (!changing_configurations).then_some("not resumed")
    }

    pub fn opened(&mut self) {
        self.opening = true;
    }

    pub fn not_opened(&mut self) {
        self.opening = false;
    }

    pub fn new_intent(&mut self, entry: Entry) {
        self.entry = entry;
        self.decide_at_resume = true;
    }

    pub fn saved(&self, reading: bool) -> bool {
        self.decide_at_resume || self.away || reading
    }

    pub fn answered(&self, started: bool, changing_configurations: bool) -> bool {
        started && !changing_configurations && !self.opening
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(id: &str) -> GuidePage {
        GuidePage { id: id.into(), feature: "EVERYONE".into(), or_else: None }
    }

    fn intro(v: &str, ids: &[&str]) -> Intro {
        Intro { version: v.into(), pages: ids.iter().map(|i| page(i)).collect() }
    }

    #[test]
    fn an_opening_decides_once_and_again_after_the_user_left() {
        let mut o = GuideOpening::new(Entry::PackGate, None);
        assert_eq!(o.resumed(), Some(Entry::PackGate));
        assert_eq!(o.resumed(), None);
        o.opened();
        assert_eq!(o.user_left(), "page opened");
        o.restarted();
        assert_eq!(o.resumed(), None);
        assert_eq!(o.user_left(), "left");
        o.restarted();
        assert_eq!(o.resumed(), Some(Entry::Launcher));
    }

    #[test]
    fn intros_newest_first_named_only_when_several() {
        let intros = [intro("0.6", &["a"]), intro("0.7", &["b", "c"])];
        assert_eq!(
            unseen(&intros, "0.6", CAP),
            vec![Shown { id: "b".into(), version: None }, Shown { id: "c".into(), version: None }]
        );
        assert_eq!(
            unseen(&intros, "", 3).iter().map(|s| s.version.clone().unwrap()).collect::<Vec<_>>(),
            ["0.7", "0.7", "0.6"]
        );
        assert!(unseen(&intros, "9.9", CAP).is_empty());
    }
}
