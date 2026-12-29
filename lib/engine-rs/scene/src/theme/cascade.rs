//! A theme's styles laid over each other for one target, as CSS would, property by property.
use super::colors::{Argb, ColorExpr};
use super::model::{Style, Theme};
use super::selector::{Set, Target};
use super::shape_path::ShapePath;
use super::values::{self, Appear, Border, Effect, Fill, Inset, Radius, Shadow, Shown, Transition, Value};
use crate::kt::{OMap, oget, oput};
use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub type Values = Rc<OMap<String, Value>>;

#[derive(Clone, PartialEq, Eq, Hash)]
struct Bucket {
    widget: String,
    part: Option<String>,
    key: Option<String>,
}

pub struct Cascade {
    pub theme: Rc<Theme>,
    // scenes checked once here, not per target; a selector and its style's index
    index: HashMap<Bucket, Vec<(usize, usize)>>,
    named: HashSet<String>,
    none: Values,
    looked: RefCell<HashMap<Target, Values>>,
    kept: RefCell<HashMap<&'static str, Rc<dyn Any>>>,
}

pub fn inherited(name: &str) -> bool {
    const BASE: [&str; 14] = [
        "color",
        "icon-color",
        "font",
        "weight",
        "scale",
        "hidden",
        "align",
        "letter-spacing",
        "stroke",
        "text-shadow",
        "font-han",
        "font-latin",
        "space-content",
        "content",
    ];
    BASE.contains(&name) || name.strip_prefix("return-icon-").is_some_and(|a| values::RETURN_ACTIONS.contains(&a))
}

const HIDDEN: &str = "hidden";
const HINT: &str = "hint";

impl Cascade {
    pub fn new(theme: Rc<Theme>, scene: &Set) -> Cascade {
        let mut index: HashMap<Bucket, Vec<(usize, usize)>> = HashMap::new();
        for (si, style) in theme.styles.iter().enumerate() {
            for (ki, sel) in style.selectors.iter().enumerate() {
                if sel.scenes.is_subset(scene) {
                    index
                        .entry(Bucket { widget: sel.widget.clone(), part: sel.part.clone(), key: sel.key.clone() })
                        .or_default()
                        .push((si, ki));
                }
            }
        }
        let named = index.keys().filter_map(|b| b.key.clone()).collect();
        Cascade {
            theme,
            index,
            named,
            none: Values::default(),
            looked: RefCell::new(HashMap::new()),
            kept: RefCell::new(HashMap::new()),
        }
    }

    /// Cached and shared by every caller.
    pub fn of(&self, target: &Target) -> Values {
        if self.index.is_empty() {
            return self.none.clone();
        }
        let general = self.general(target);
        if let Some(v) = self.looked.borrow().get(&general) {
            return v.clone();
        }
        let own = self.own(&general, &|_| true);
        let out = if general.part.is_none() {
            own
        } else {
            let mut key = Target { part: None, ..general.clone() };
            key.part = None;
            let mut m: OMap<String, Value> = self
                .of(&key)
                .iter()
                .filter(|(k, _)| inherited(k) && !(k == HIDDEN && general.part.as_deref() == Some(HINT)))
                .cloned()
                .collect();
            for (k, v) in own {
                oput(&mut m, k, v);
            }
            m
        };
        let out = Rc::new(out);
        self.looked.borrow_mut().insert(general, out.clone());
        out
    }

    // so the 26 letters are one cache entry, not 26
    fn general(&self, t: &Target) -> Target {
        match &t.key {
            Some(k) if !self.named.contains(k) => Target { key: None, ..t.clone() },
            _ => t.clone(),
        }
    }

    /// What a look keeps with the cascade, under a name its type owns.
    pub fn kept<T: Any>(&self, key: &'static str, make: impl FnOnce() -> T) -> Rc<T> {
        if let Some(v) = self.kept.borrow().get(key) {
            return v.clone().downcast::<T>().unwrap_or_else(|_| panic!("kept {key} under another type"));
        }
        let v = Rc::new(make());
        self.kept.borrow_mut().insert(key, v.clone());
        v
    }

    /// A long press's key in focus takes its border from `popup:selected`. Not cached.
    pub fn stated(&self, target: &Target, state: &str) -> OMap<String, Value> {
        self.own(&self.general(target), &|sel| sel.states.contains(state))
    }

    pub fn sources(&self, target: &Target) -> OMap<String, usize> {
        let general = self.general(target);
        let mut own: OMap<String, usize> = Vec::new();
        for s in self.winners(&general, &|_| true) {
            for (k, _) in &self.theme.styles[s].values {
                oput(&mut own, k.clone(), s);
            }
        }
        if general.part.is_none() {
            return own;
        }
        let mut key: OMap<String, usize> = self
            .sources(&Target { part: None, ..general.clone() })
            .into_iter()
            .filter(|(k, _)| inherited(k) && !(k == HIDDEN && general.part.as_deref() == Some(HINT)))
            .collect();
        for (k, v) in own {
            oput(&mut key, k, v);
        }
        key
    }

    fn own(&self, target: &Target, by: &dyn Fn(&super::selector::Selector) -> bool) -> OMap<String, Value> {
        let mut out: OMap<String, Value> = Vec::new();
        for s in self.winners(target, by) {
            for (k, v) in &self.theme.styles[s].values {
                oput(&mut out, k.clone(), v.clone());
            }
        }
        out
    }

    fn winners(&self, target: &Target, by: &dyn Fn(&super::selector::Selector) -> bool) -> Vec<usize> {
        let mut best: HashMap<usize, i32> = HashMap::new();
        let mut from = |b: &Bucket| {
            if let Some(list) = self.index.get(b) {
                for &(si, ki) in list {
                    let sel = &self.theme.styles[si].selectors[ki];
                    let sp = sel.specificity();
                    if by(sel) && sel.selects(target) && sp > *best.get(&si).unwrap_or(&-1) {
                        best.insert(si, sp);
                    }
                }
            }
        };
        from(&Bucket { widget: target.widget.clone(), part: target.part.clone(), key: None });
        if target.key.is_some() {
            from(&Bucket { widget: target.widget.clone(), part: target.part.clone(), key: target.key.clone() });
        }
        let mut v: Vec<(usize, i32)> = best.into_iter().collect();
        let styles: &[Style] = &self.theme.styles;
        v.sort_by_key(|&(si, sp)| (sp, styles[si].order));
        v.into_iter().map(|(si, _)| si).collect()
    }
}

/// A theme's cascades by scene, the least recently used dropped first.
pub struct Cascades {
    pub theme: Rc<Theme>,
    made: RefCell<Vec<(Set, Rc<Cascade>)>>,
    named: HashSet<String>,
}

pub const KEPT: usize = 32;

impl Cascades {
    pub fn new(theme: Rc<Theme>) -> Cascades {
        let named =
            theme.styles.iter().flat_map(|s| s.selectors.iter().flat_map(|sel| sel.scenes.iter().cloned())).collect();
        Cascades { theme, made: RefCell::new(Vec::new()), named }
    }

    pub fn of(&self, scene: &Set) -> Rc<Cascade> {
        let asked: Set = scene.iter().filter(|s| self.named.contains(*s)).cloned().collect();
        let mut made = self.made.borrow_mut();
        let c = match made.iter().position(|(k, _)| *k == asked) {
            Some(i) => made.remove(i).1,
            None => Rc::new(Cascade::new(self.theme.clone(), &asked)),
        };
        made.push((asked, c.clone()));
        if made.len() > KEPT {
            made.remove(0);
        }
        c
    }

    pub fn size(&self) -> usize {
        self.made.borrow().len()
    }
}

fn get<'a>(v: &'a OMap<String, Value>, k: &str) -> Option<&'a Value> {
    oget(v, k)
}

pub struct KeyLook<'a> {
    pub v: &'a OMap<String, Value>,
    pub theme: &'a Theme,
}

impl KeyLook<'_> {
    pub fn fill(&self) -> Option<&Fill> {
        match get(self.v, "fill") {
            Some(Value::OfFill(f)) => Some(f),
            _ => None,
        }
    }
    pub fn overlay(&self) -> Option<Argb> {
        match get(self.v, "overlay") {
            Some(Value::OfColor(c)) => Some(self.theme.color(c)),
            _ => None,
        }
    }
    /// What is laid on the key while it is pressed.
    pub fn pressed_overlay(&self) -> Option<Argb> {
        self.overlay().filter(|o| !o.transparent() && self.press() != "face")
    }
    fn word(&self, n: &str) -> Option<&str> {
        match get(self.v, n) {
            Some(Value::Word(w)) => Some(w),
            _ => None,
        }
    }
    fn number(&self, n: &str) -> Option<f64> {
        match get(self.v, n) {
            Some(Value::Number(x)) => Some(*x),
            _ => None,
        }
    }
    pub fn shape(&self) -> &str {
        self.word("shape").unwrap_or("rect")
    }
    pub fn radius(&self) -> Radius {
        match get(self.v, "radius") {
            Some(Value::OfRadius(r)) => r.clone(),
            _ => Radius { corners: [0.0; 4], half: false },
        }
    }
    pub fn border(&self) -> Border {
        match get(self.v, "border") {
            Some(Value::OfBorder(b)) => b.clone(),
            _ => Border::NONE,
        }
    }
    pub fn shadow(&self) -> Shadow {
        match get(self.v, "shadow") {
            Some(Value::OfShadow(s)) => s.clone(),
            _ => Shadow::NONE,
        }
    }
    pub fn inset(&self) -> Inset {
        match get(self.v, "inset") {
            Some(Value::OfInset(i)) => *i,
            _ => Inset { top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 },
        }
    }
    pub fn press(&self) -> &str {
        self.word("press").unwrap_or("tint")
    }
    pub fn path(&self) -> Option<&ShapePath> {
        match get(self.v, "shape") {
            Some(Value::OfPath(p)) => Some(p),
            _ => None,
        }
    }
    pub fn inner_shadow(&self) -> Option<Shadow> {
        match get(self.v, "inner-shadow") {
            Some(Value::OfShadow(s)) if s.color.is_some() => Some(s.clone()),
            _ => None,
        }
    }
    pub fn depth(&self) -> f64 {
        self.number("depth").unwrap_or(0.0)
    }
    pub fn depth_color(&self) -> Argb {
        if let Some(Value::OfColor(c)) = get(self.v, "depth-color") {
            return self.theme.color(c);
        }
        if let Some(Fill::Solid(c)) = self.fill() {
            return self.theme.color(&ColorExpr::Fn { name: "darker".into(), args: vec![c.clone()], percent: 20.0 });
        }
        Argb(0x40000000)
    }
    pub fn tail(&self) -> bool {
        match get(self.v, "tail") {
            Some(Value::Flag(f)) => *f,
            _ => true,
        }
    }
    pub fn size(&self) -> f64 {
        match get(self.v, "size") {
            Some(Value::Percent(p)) => *p / 100.0,
            _ => 1.0,
        }
    }
    pub fn offset(&self) -> f64 {
        self.number("offset").unwrap_or(0.0)
    }
    pub fn transition(&self) -> Option<Transition> {
        match get(self.v, "transition") {
            Some(Value::OfTransition(t)) => Some(t.clone()),
            _ => None,
        }
    }
    pub fn appear(&self) -> Option<Appear> {
        match get(self.v, "appear") {
            Some(Value::OfAppear(a)) => Some(a.clone()),
            _ => None,
        }
    }
    pub fn press_scale(&self) -> f64 {
        self.number("press-scale").unwrap_or(100.0) / 100.0
    }
    pub fn press_sink(&self) -> f64 {
        self.number("press-sink").unwrap_or(0.0)
    }
    pub fn effect(&self) -> Option<Effect> {
        match get(self.v, "effect") {
            Some(Value::OfEffect(e)) => e.clone(),
            _ => None,
        }
    }
    pub fn sticker(&self) -> Option<&str> {
        self.word("sticker").filter(|w| *w != values::NONE)
    }
}

#[derive(Clone)]
pub struct TextLook<'a> {
    pub v: std::borrow::Cow<'a, OMap<String, Value>>,
    pub theme: &'a Theme,
}

impl<'a> TextLook<'a> {
    pub fn new(v: &'a OMap<String, Value>, theme: &'a Theme) -> Self {
        TextLook { v: std::borrow::Cow::Borrowed(v), theme }
    }
    fn g(&self, n: &str) -> Option<&Value> {
        oget(&self.v, n)
    }
    pub fn color(&self) -> Argb {
        match self.g("color") {
            Some(Value::OfColor(c)) => self.theme.color(c),
            _ => Argb(0xFF000000u32 as i32),
        }
    }
    pub fn icon_color(&self) -> Argb {
        match self.g("icon-color") {
            Some(Value::OfColor(c)) => self.theme.color(c),
            _ => self.color(),
        }
    }
    pub fn font(&self) -> String {
        match self.g("font") {
            Some(Value::Word(w)) => w.clone(),
            _ => "system".into(),
        }
    }
    pub fn weight(&self) -> i32 {
        match self.g("weight") {
            Some(Value::Number(n)) => *n as i32,
            _ => 400,
        }
    }
    pub fn scale(&self) -> f64 {
        match self.g("scale") {
            Some(Value::Number(n)) => *n / 100.0,
            _ => 1.0,
        }
    }
    pub fn hidden(&self) -> bool {
        matches!(self.g("hidden"), Some(Value::Flag(true)))
    }
    pub fn align(&self) -> String {
        match self.g("align") {
            Some(Value::Word(w)) => w.clone(),
            _ => values::CENTER.into(),
        }
    }
    pub fn letter_spacing(&self) -> f64 {
        match self.g("letter-spacing") {
            Some(Value::Number(n)) => *n,
            _ => 0.0,
        }
    }
    pub fn font_han(&self) -> Option<String> {
        match self.g("font-han") {
            Some(Value::Word(w)) => Some(w.clone()),
            _ => None,
        }
    }
    pub fn font_latin(&self) -> Option<String> {
        match self.g("font-latin") {
            Some(Value::Word(w)) => Some(w.clone()),
            _ => None,
        }
    }
    pub fn stroke(&self) -> Option<Border> {
        match self.g("stroke") {
            Some(Value::OfBorder(b)) if b.width > 0.0 && b.color.is_some() => Some(b.clone()),
            _ => None,
        }
    }
    pub fn text_shadow(&self) -> Option<Shadow> {
        match self.g("text-shadow") {
            Some(Value::OfShadow(s)) if s.color.is_some() => Some(s.clone()),
            _ => None,
        }
    }
    pub fn space_content(&self) -> Option<Shown> {
        match self.g("space-content") {
            Some(Value::OfShown(s)) => Some(s.clone()),
            _ => None,
        }
    }
    pub fn return_icon(&self, action: &str) -> Option<Shown> {
        match self.g(&format!("return-icon-{action}")) {
            Some(Value::OfShown(s)) => Some(s.clone()),
            _ => None,
        }
    }
    pub fn content(&self) -> Option<String> {
        match self.g("content") {
            Some(Value::OfShown(Shown::Icon(n))) => Some(n.clone()),
            _ => None,
        }
    }
    /// Itself, but not hidden: the label a sticker stands in for.
    pub fn shown(&self) -> TextLook<'a> {
        if !self.hidden() {
            return self.clone();
        }
        let mut v = self.v.clone().into_owned();
        oput(&mut v, "hidden".into(), Value::Flag(false));
        TextLook { v: std::borrow::Cow::Owned(v), theme: self.theme }
    }
}
