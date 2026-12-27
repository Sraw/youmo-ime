//! Kotlin `LookTheme`: a theme 3.0's look as a theme 4.0, its files named by their names alone (4.0 takes no path).
use super::*;
use crate::kt::encoded;
use crate::rules::key_names;
use crate::theme::blank_keys::REQUIRED_ROLES;
use crate::theme::colors::{Argb, ColorExpr};
use crate::theme::model;
use crate::theme::reader::MAX_NAME;
use crate::theme::selector::{Selector, Set};
use crate::theme::values::{Border, Fill, Inset, Radius, Shadow, Value};
use std::collections::HashMap;
use std::hash::Hash;
use std::rc::Rc;

pub const KEY_FONT: &str = "key";
pub const CANDIDATE_FONT: &str = "candidate";
/// Past the reader's own limit when single keys' faces all differ.
pub const MAX_STYLES: usize = 100 + 10 * Keys::MAX_OVERRIDES;
const MAX_FILE: usize = 128;
const MAX_EXTENSION: usize = 10;
const UNSAFE: &str = ",()/\\:*?\"<>|";
const MAX_KEY_NAME: usize = 32;
const VERSION: &str = "4.0";
const FLAT: &str = "flat";
const LANDSCAPE: &str = "landscape";
const COMPACT: &str = "compact";
const FLOATING: &str = "floating";
const PRESSED: &str = "pressed";
const FLAT_SPACE_RADIUS_DP: i32 = 3;
const POPUP_SHADOW_DP: f64 = 2.0;
const POPUP_SHADOW: Argb = Argb(0x3300_0000);

/// Kotlin `LookTheme.xml` of a file read: [theme_name]'s name, its text as theme.xml has it.
pub fn xml(file: &ThemeLookFile) -> Result<String, String> {
    crate::theme::writer::write(&theme(&file.look, &theme_name(&file.name), file.dark))
}

/// Kotlin `LookTheme.themeName`.
pub fn theme_name(name: &[u16]) -> Units {
    let name = cut(name, MAX_NAME);
    if name.iter().all(|c| blank(*c)) { "theme".encode_utf16().collect() } else { name.to_vec() }
}

/// Kotlin `LookTheme.fileNames`: each file of [look] and its name in the pack, numbered where another took the name
/// (`a~2.png`), so two images of one name in two folders stay two.
pub fn file_names(look: &ThemeLook) -> Vec<(&Units, Units)> {
    let mut taken = HashSet::new();
    // the number to try first of a name as cut: those before it are taken, and a scan from 1 for each of many files is long
    let mut next: HashMap<(Units, Units), usize> = HashMap::new();
    let numbered = |path: &[u16]| {
        let name = safe(path);
        let dot = name.iter().rposition(|c| *c == u16::from(b'.'));
        let dot = dot.filter(|d| *d > 0 && name.len() - d <= MAX_EXTENSION).unwrap_or(name.len());
        let (stem, extension) = name.split_at(dot);
        let n = next.entry((cut(stem, MAX_FILE - extension.len()).to_vec(), extension.to_vec())).or_insert(1);
        loop {
            let number: Units = if *n == 1 { Vec::new() } else { format!("~{n}").encode_utf16().collect() };
            let made = [cut(stem, MAX_FILE - extension.len() - number.len()), &number, extension].concat();
            *n += 1;
            if taken.insert(made.clone()) {
                return made;
            }
        }
    };
    let files = look.files();
    let names: Vec<Units> = files.iter().map(|f| f.as_slice()).map(numbered).collect();
    files.into_iter().zip(names).collect()
}

fn blank(c: u16) -> bool {
    char::from_u32(c.into()).is_some_and(crate::kt::is_whitespace)
}

/// The name [path] ends in, with what theme 4.0 takes in none made `_`.
fn safe(path: &[u16]) -> Units {
    let from = path.iter().rposition(|c| *c == u16::from(b'/')).map_or(0, |i| i + 1);
    let not = |c: u16| c < 0x20 || blank(c) || UNSAFE.bytes().any(|u| u16::from(u) == c);
    let name: Units = path[from..].iter().map(|&c| if not(c) { u16::from(b'_') } else { c }).collect();
    if name.iter().all(|c| *c == u16::from(b'.')) { vec![u16::from(b'_')] } else { name }
}

/// [n] units at most, the first half of a pair not left at the end.
fn cut(s: &[u16], n: usize) -> &[u16] {
    if s.len() <= n {
        return s;
    }
    if (0xD800..0xDC00).contains(&s[n - 1]) { &s[..n - 1] } else { &s[..n] }
}

/// Kotlin `LookTheme.candidateFont`: the candidates' font and weight, none where neither is set.
pub fn candidate_font(text: &Text) -> Option<(&'static str, i32)> {
    match text.candidate_font {
        Some(_) => Some((CANDIDATE_FONT, text.candidate_weight)),
        None => (text.candidate_weight != CANDIDATE_WEIGHT).then_some(("system", text.candidate_weight)),
    }
}

/// Kotlin `LookTheme.theme`.
pub fn theme(look: &ThemeLook, name: &[u16], dark: bool) -> model::Theme {
    let keys = &look.keys;
    let names: HashMap<&Units, String> = file_names(look).into_iter().map(|(p, n)| (p, encoded(&n))).collect();
    let mut s = Styles { names: &names, styles: Vec::new() };
    let gap = keys.gap;
    if look.picture.is_some() && look.base == BoardBase::Picture {
        s.one(of("keyboard"), [("fill", picture(None, None, None))]);
    } else {
        s.one(of("keyboard"), [("fill", solid("background"))]);
        s.one(of("keyboard").scene(FLAT), [("fill", solid("keyboard"))]);
    }
    let bar = match look.bar {
        BarBase::Transparent => transparent(),
        BarBase::Color => solid("bar"),
        BarBase::Picture { blur_dp, brightness } => picture(Some(blur_dp), Some(brightness), None),
    };
    s.one(of("bar"), [("fill", bar)]);
    s.one(of("panel"), [("fill", transparent())]);
    s.one(of("panel").scene(FLAT), [("fill", solid("bar"))]);
    let text = &look.text;
    let key = of("key");
    let border = Border { width: keys.border_dp.into(), color: Some(reference("keyBorder")) };
    let shadow = Shadow { dx: 0.0, dy: keys.shadow_dp.into(), blur: 0.0, color: Some(reference("keyShadow")) };
    s.one(
        key.clone(),
        [
            ("fill", s.face(&keys.letter.fill, "key")),
            ("radius", radius(keys.radius_dp)),
            ("border", Value::OfBorder(if keys.border_dp > 0 { border } else { Border::NONE })),
            ("shadow", Value::OfShadow(if keys.shadow_dp > 0 { shadow } else { Shadow::NONE })),
            ("inset", inset(gap.v, gap.h)),
            ("color", color("keyText")),
            ("icon-color", color("keyText")),
            ("font", word(if text.key_font.is_some() { KEY_FONT } else { "system" })),
            ("weight", Value::Number(text.key_weight.into())),
            ("scale", Value::Number(text.key_scale.into())),
            ("press", press(keys)),
        ],
    );
    let (compact, compact_land) = (Gap::compact(gap.v), Gap::compact(gap.v_land));
    s.one(key.scene(LANDSCAPE), [("inset", inset(gap.v_land, gap.h_land))]);
    s.one(key.scene(COMPACT), [("inset", inset(compact, gap.h))]);
    s.one(key.scene(COMPACT).scene(LANDSCAPE), [("inset", inset(compact_land, gap.h_land))]);
    s.one(key.state(PRESSED), [("overlay", color("keyPressHighlight"))]);
    let texts = |c: &str| [("color", color(c)), ("icon-color", color(c))];
    for (kind, k, face, c) in
        [("function", &keys.function, "altKey", "altKeyText"), ("enter", &keys.enter, "accentKey", "accentKeyText")]
    {
        s.one(key.kind(kind), [("fill", s.face(&k.fill, face))].into_iter().chain(texts(c)));
    }
    s.one(key.kind("space"), [("fill", s.face(&keys.space.fill, "key"))]);
    for (kind, k, face) in kinds(keys) {
        s.pressed(vec![key.kind(kind).state(PRESSED)], &k.pressed, Some(face));
    }
    s.pressed(vec![key.scene(FLAT).kind("space").state(PRESSED)], &keys.space.pressed, Some("spaceBar"));
    s.one(key.kind("alt-text"), texts("altKeyText"));
    s.add(vec![key.part("mark"), key.part("shortcut")], texts("keyHint"));
    s.one(key.part("shortcut"), [("scale", Value::Number(100.0))]);
    s.one(key.kind("enter").part("mark"), [("color", color("accentKeyText"))]);
    s.one(key.part("badge"), [("icon-color", color("altKeyText"))]);
    s.one(key.state("locked").part("badge"), [("icon-color", color("accentKey"))]);
    s.one(single(key_names::ALL, "reading").state("on"), texts("accentKey"));
    s.one(key.scene(FLAT), [("fill", transparent()), ("shadow", Value::OfShadow(Shadow::NONE)), ("radius", radius(0))]);
    s.one(
        key.scene(FLAT).kind("space"),
        [("fill", solid("spaceBar")), ("shape", word("bar")), ("radius", radius(FLAT_SPACE_RADIUS_DP))],
    );
    s.one(key.scene(FLAT).kind("enter"), [("fill", solid("accentKey")), ("shape", word("circle"))]);
    // single keys after their kinds, so they win the tie
    s.overrides(keys);
    let popup =
        Shadow { dx: 0.0, dy: POPUP_SHADOW_DP, blur: POPUP_SHADOW_DP, color: Some(ColorExpr::Literal(POPUP_SHADOW)) };
    s.add(
        vec![of("preview"), of("popup")],
        [
            ("fill", solid("popupBackground")),
            ("color", color("popupText")),
            ("radius", radius(keys.radius_dp)),
            ("shadow", Value::OfShadow(popup)),
        ],
    );
    s.one(
        of("popup").state("selected"),
        [("fill", solid("genericActiveBackground")), ("color", color("genericActiveForeground"))],
    );
    let half = Value::OfRadius(Radius { corners: [0.0; 4], half: true });
    s.one(
        of("menu"),
        [("fill", solid("popupBackground"))].into_iter().chain(texts("popupText")).chain([("radius", half)]),
    );
    s.one(of("menu").state("selected"), [("fill", solid("accentKey"))].into_iter().chain(texts("accentKeyText")));
    // the keyboard's colour on the bar's, the default, is next to no difference in most palettes
    s.one(
        of("picker").state("selected").part("categories"),
        [("fill", solid("accentKey")), ("color", color("accentKeyText"))],
    );
    // no rounder than a radius is read (else no theme is made and no keyboard drawn)
    let floating = |flat: bool, h: i32, v: i32| {
        let own = if flat { 0 } else { keys.radius_dp };
        radius(if keys.radius_dp == 0 { 0 } else { (own + h.min(v)).min(Keys::MAX_RADIUS_DP) })
    };
    let keyboard = of("keyboard").scene(FLOATING);
    for (scenes, v, v_land) in [(&[][..], gap.v, gap.v_land), (&[COMPACT][..], compact, compact_land)] {
        for flat in [false, true] {
            let form = if flat { keyboard.scene(FLAT) } else { keyboard.clone() };
            let form = scenes.iter().fold(form, |f, s| f.scene(s));
            s.one(form.clone(), [("radius", floating(flat, gap.h, v))]);
            s.one(form.scene(LANDSCAPE), [("radius", floating(flat, gap.h_land, v_land))]);
        }
    }
    if let Some((font, weight)) = candidate_font(text) {
        s.one(of("candidate"), [("font", word(font)), ("weight", Value::Number(weight.into()))]);
    }
    let picture = look.picture.as_ref().map(|p| {
        let mut cuts = vec![("portrait".to_string(), names[&p.portrait.file].clone())];
        cuts.extend(p.landscape.iter().map(|l| (LANDSCAPE.to_string(), names[&l.file].clone())));
        model::Picture {
            src: names[&p.src].clone(),
            brightness: p.brightness.into(),
            blur_dp: p.blur_dp.into(),
            cuts,
            animated: false,
        }
    });
    let fonts = [(KEY_FONT, &text.key_font), (CANDIDATE_FONT, &text.candidate_font)];
    let colors: OMap<String, Argb> =
        COLORS.iter().zip(look.palette.0).map(|((_, name), c)| (name.to_string(), Argb(c))).collect();
    model::Theme {
        name: encoded(name),
        dark,
        version: VERSION.into(),
        base_colors: colors.clone(),
        dark_colors: dark.then(|| colors.clone()),
        colors,
        styles: Rc::new(s.styles),
        fonts: fonts.iter().filter_map(|(n, f)| f.as_ref().map(|f| (n.to_string(), names[f].clone()))).collect(),
        icons: Vec::new(),
        picture,
        variants: (!dark, dark),
        meta: None,
        system_colors: model::SystemColors::default(),
        sound_files: Vec::new(),
        key_sounds: Rc::new(Vec::new()),
        dark_picture: None,
        tinted_icons: Vec::new(),
        pet: None,
    }
}

type Kinds<'a> = [(&'static str, &'a KindStyle, &'static str); 4];

fn kinds(keys: &Keys) -> Kinds<'_> {
    [
        ("letter", &keys.letter, "key"),
        ("function", &keys.function, "altKey"),
        ("enter", &keys.enter, "accentKey"),
        ("space", &keys.space, "key"),
    ]
}

/// A single key as its styles are written: what it sets, and what it has with its role's on every board.
struct Single {
    selector: Selector,
    required: bool,
    own_label: KeyLabel,
    role_label: Option<KeyLabel>,
    fill: Option<KeyFill>,
    pressed: Option<KeyPressed>,
}

impl Single {
    fn hides_label(&self) -> bool {
        self.own_label == KeyLabel::Hide && (!self.required || matches!(self.fill, Some(KeyFill::Image(_))))
    }
}

/// [keys]' single keys theme 4.0 can name, by name: `*/Shift`, `*/,` select nothing and would make the whole theme
/// unreadable. An id outranks a role in theme 4.0, so what `*/shift` sets is folded into `qwerty/shift`'s own styles.
fn singles(keys: &Keys) -> Vec<Single> {
    let mut named: Vec<(&Units, String, String, &KeyOverride)> = keys
        .overrides
        .iter()
        .filter_map(|(name, o)| {
            let (board, key) = key_names::split(&encoded(name)).ok()?;
            let known = board != key_names::ALL || key_names::is_role(&key);
            (crate::kt::len16(&key) <= MAX_KEY_NAME && known).then_some((name, board, key, o))
        })
        .collect();
    named.sort_by(|a, b| a.0.cmp(b.0));
    let roles: HashMap<String, &KeyOverride> =
        named.iter().filter(|n| n.1 == key_names::ALL).map(|n| (n.2.clone(), n.3)).collect();
    named
        .iter()
        .map(|(_, board, key, own)| {
            let all = roles.get(key).filter(|_| board != key_names::ALL);
            Single {
                selector: single(board, key),
                required: REQUIRED_ROLES.contains(&key.as_str()),
                own_label: own.label,
                role_label: all.map(|a| a.label),
                fill: own.fill.clone().or_else(|| all.and_then(|a| a.fill.clone())),
                pressed: own.pressed.clone().or_else(|| all.and_then(|a| a.pressed.clone())),
            }
        })
        .collect()
}

/// Kotlin's `groupBy`: the groups in the order each came first.
fn grouped<K: Hash + Eq + Clone>(items: impl Iterator<Item = (K, Selector)>) -> Vec<(K, Vec<Selector>)> {
    let mut at: HashMap<K, usize> = HashMap::new();
    let mut out: Vec<(K, Vec<Selector>)> = Vec::new();
    for (k, s) in items {
        let i = *at.entry(k.clone()).or_insert_with(|| {
            out.push((k, Vec::new()));
            out.len() - 1
        });
        out[i].1.push(s);
    }
    out
}

fn each(keys: &[Selector], form: impl Fn(&Selector) -> Selector) -> Vec<Selector> {
    keys.iter().map(form).collect()
}

fn all<K>(groups: &[(K, Vec<Selector>)], form: impl Fn(&Selector) -> Selector) -> Vec<Selector> {
    groups.iter().flat_map(|(_, ks)| ks).map(form).collect()
}

struct Styles<'a> {
    names: &'a HashMap<&'a Units, String>,
    styles: Vec<model::Style>,
}

impl Styles<'_> {
    /// None of no selector: Kotlin asks before each.
    fn add<'v>(&mut self, selectors: Vec<Selector>, values: impl IntoIterator<Item = (&'v str, Value)>) {
        if selectors.is_empty() {
            return;
        }
        let values = values.into_iter().map(|(p, v)| (p.to_string(), v)).collect();
        self.styles.push(model::Style { selectors, values, order: self.styles.len() as i32, line: 0 });
    }

    fn one<'v>(&mut self, selector: Selector, values: impl IntoIterator<Item = (&'v str, Value)>) {
        self.add(vec![selector], values);
    }

    fn face(&self, f: &KeyFill, color: &str) -> Value {
        match f {
            KeyFill::Color => solid(color),
            KeyFill::Image(s) => self.image(s, Some(color)),
            KeyFill::Picture { blur_dp, brightness } => picture(Some(*blur_dp), Some(*brightness), Some(color)),
        }
    }

    fn pressed(&mut self, selectors: Vec<Selector>, p: &KeyPressed, color: Option<&str>) {
        let fill = match p {
            KeyPressed::Darken => return,
            KeyPressed::Color(argb) => Value::OfFill(Fill::Solid(ColorExpr::Literal(Argb(*argb)))),
            KeyPressed::Image(s) => self.image(s, color),
        };
        self.add(selectors, [("fill", fill), ("press", word("face"))]);
    }

    // an inset past an image's side (a 3.0 file has no bound) clamped to that side: theme 4 takes four digits at most
    fn image(&self, s: &NineSlice, fallback: Option<&str>) -> Value {
        Value::OfFill(Fill::Image {
            file: self.names[&s.file].clone(),
            insets: s.insets.iter().map(|i| (*i).clamp(0, NineSlice::MAX_SIDE)).collect(),
            px_per_dp: s.px_per_dp,
            fallback: fallback.map(reference),
        })
    }

    fn overrides(&mut self, keys: &Keys) {
        let named = singles(keys);
        let with = |k: &Single, v| (v, k.selector.clone());
        let fills = grouped(named.iter().filter_map(|k| k.fill.clone().map(|f| with(k, f))));
        let set = named.iter().filter(|k| k.pressed != Some(KeyPressed::Darken));
        let pressed = grouped(set.filter_map(|k| k.pressed.clone().map(|p| (p, k.selector.clone()))));
        let dark = named.iter().filter(|k| k.pressed == Some(KeyPressed::Darken));
        let darkened = grouped(dark.map(|k| (k.fill.clone(), k.selector.clone())));
        let flat_space = |k: &Selector| k.scene(FLAT).kind("space");
        for (f, ks) in &fills {
            self.add(ks.clone(), [("fill", self.face(f, "key"))]);
            self.add(each(ks, |k| k.kind("function")), [("fill", self.face(f, "altKey"))]);
        }
        for (p, ks) in &pressed {
            self.pressed(each(ks, |k| k.state(PRESSED)), p, Some("key"));
            if let KeyPressed::Image(_) = p {
                self.pressed(each(ks, |k| k.kind("function").state(PRESSED)), p, Some("altKey"));
            }
        }
        for (f, ks) in &darkened {
            let ks = each(ks, |k| k.state(PRESSED));
            let face = |s: &Self, k: &KindStyle, c| s.face(f.as_ref().unwrap_or(&k.fill), c);
            self.add(ks.clone(), [("fill", face(self, &keys.letter, "key")), ("press", press(keys))]);
            self.add(each(&ks, |k| k.kind("function")), [("fill", face(self, &keys.function, "altKey"))]);
            self.add(each(&ks, |k| k.kind("space")), [("fill", face(self, &keys.space, "key"))]);
        }
        self.add(all(&fills, |k| k.scene(FLAT)), [("fill", transparent())]);
        let how = if keys.press == PressEffect::Ripple { "ripple" } else { "face" };
        let flat_pressed = |k: &Selector| k.scene(FLAT).state(PRESSED);
        self.add(all(&pressed, flat_pressed), [("fill", transparent()), ("press", word(how))]);
        self.add(all(&darkened, flat_pressed), [("fill", transparent())]);
        for (f, ks) in &fills {
            self.add(each(ks, |k| k.kind("enter")), [("fill", self.face(f, "accentKey"))]);
            self.add(each(ks, flat_space), [("fill", self.face(f, "spaceBar"))]);
        }
        for (p, ks) in &pressed {
            let mut enter = each(ks, |k| k.kind("enter").state(PRESSED));
            let space = each(ks, |k| flat_space(k).state(PRESSED));
            if let KeyPressed::Image(_) = p {
                self.pressed(enter, p, Some("accentKey"));
                self.pressed(space, p, Some("spaceBar"));
            } else {
                enter.extend(space);
                self.pressed(enter, p, None);
            }
        }
        for (f, ks) in &darkened {
            let ks = each(ks, |k| k.state(PRESSED));
            let enter = self.face(f.as_ref().unwrap_or(&keys.enter.fill), "accentKey");
            self.add(each(&ks, |k| k.kind("enter")), [("fill", enter)]);
            let space = f.as_ref().map_or_else(|| solid("spaceBar"), |f| self.face(f, "spaceBar"));
            self.add(each(&ks, flat_space), [("fill", space)]);
        }
        // a face of its own and no pressed one: its kind's pressed face, by its name
        let faced: Vec<Selector> = named
            .iter()
            .filter(|k| k.fill.is_some() && k.pressed.is_none())
            .map(|k| k.selector.state(PRESSED))
            .collect();
        for (kind, k, color) in kinds(keys) {
            self.pressed(each(&faced, |f| f.kind(kind)), &k.pressed, Some(color));
        }
        self.pressed(each(&faced, flat_space), &keys.space.pressed, Some("spaceBar"));
        self.labels(keys, &named);
    }

    fn labels(&mut self, keys: &Keys, named: &[Single]) {
        // 4.0 refuses a blank required key, and a 3.0 theme the app took must convert to one it takes
        let label = |ks: &[&Single], form: &dyn Fn(&Selector) -> Selector| -> Vec<Selector> {
            ks.iter().map(|k| form(&k.selector).part("label")).collect()
        };
        let both = |ks: &[&Single], form: &dyn Fn(&Selector) -> Selector| -> Vec<Selector> {
            let mut out = label(ks, &|k| form(&k.scene(FLAT).kind("enter")));
            out.extend(label(ks, &|k| form(&k.scene(FLAT).kind("space"))));
            out
        };
        let hidden = |on| [("hidden", Value::Flag(on))];
        let hid: Vec<&Single> = named.iter().filter(|k| k.hides_label()).collect();
        self.add(label(&hid, &Selector::clone), hidden(true));
        let required: Vec<&Single> = hid.into_iter().filter(|k| k.required).collect();
        self.add(label(&required, &|k| k.scene(FLAT)), hidden(false));
        self.add(both(&required, &Selector::clone), hidden(true));
        let coloured = |p: Option<&KeyPressed>| matches!(p, Some(KeyPressed::Color(_)));
        let own: Vec<&Single> = required.iter().copied().filter(|k| coloured(k.pressed.as_ref())).collect();
        self.add(label(&own, &|k| k.state(PRESSED)), hidden(false));
        self.add(both(&own, &|k| k.state(PRESSED)), hidden(false));
        let kinds_own: Vec<&Single> = required.into_iter().filter(|k| k.pressed.is_none()).collect();
        for (kind, _, _) in kinds(keys).into_iter().filter(|(_, k, _)| coloured(Some(&k.pressed))) {
            self.add(label(&kinds_own, &|k| k.kind(kind).state(PRESSED)), hidden(false));
            if kind == "enter" || kind == "space" {
                self.add(label(&kinds_own, &|k| k.scene(FLAT).kind(kind).state(PRESSED)), hidden(false));
            }
        }
        let shown: Vec<&Single> =
            named.iter().filter(|k| k.own_label == KeyLabel::Show && k.role_label == Some(KeyLabel::Hide)).collect();
        self.add(label(&shown, &Selector::clone), hidden(false));
    }
}

fn of(widget: &str) -> Selector {
    Selector {
        scenes: Set::new(),
        widget: widget.into(),
        board: None,
        key: None,
        star_role: None,
        classes: Set::new(),
        roles: Set::new(),
        states: Set::new(),
        part: None,
    }
}

fn single(board: &str, key: &str) -> Selector {
    if board == key_names::ALL {
        Selector { star_role: Some(key.into()), ..of("key") }
    } else {
        Selector { board: Some(board.into()), key: Some(key.into()), ..of("key") }
    }
}

/// Kotlin's `Selector.with`, a part each.
impl Selector {
    fn scene(&self, scene: &str) -> Selector {
        let mut s = self.clone();
        s.scenes.insert(scene.into());
        s
    }

    fn kind(&self, kind: &str) -> Selector {
        let mut s = self.clone();
        s.classes.insert(kind.into());
        s
    }

    fn state(&self, state: &str) -> Selector {
        let mut s = self.clone();
        s.states.insert(state.into());
        s
    }

    fn part(&self, part: &str) -> Selector {
        Selector { part: Some(part.into()), ..self.clone() }
    }
}

fn reference(name: &str) -> ColorExpr {
    ColorExpr::Ref(name.into())
}

fn solid(color: &str) -> Value {
    Value::OfFill(Fill::Solid(reference(color)))
}

fn transparent() -> Value {
    Value::OfFill(Fill::Solid(ColorExpr::Literal(Argb::TRANSPARENT)))
}

fn picture(blur_dp: Option<i32>, brightness: Option<i32>, over: Option<&str>) -> Value {
    Value::OfFill(Fill::Picture {
        blur_dp: blur_dp.map(f64::from),
        brightness: brightness.map(f64::from),
        over: over.map(reference),
    })
}

fn color(name: &str) -> Value {
    Value::OfColor(reference(name))
}

fn word(w: &str) -> Value {
    Value::Word(w.into())
}

fn radius(dp: i32) -> Value {
    Value::OfRadius(Radius { corners: [dp.into(); 4], half: false })
}

fn inset(v: i32, h: i32) -> Value {
    Value::OfInset(Inset { top: v.into(), right: h.into(), bottom: v.into(), left: h.into() })
}

fn press(keys: &Keys) -> Value {
    word(if keys.press == PressEffect::Ripple { "ripple" } else { "tint" })
}
