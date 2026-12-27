//! Layouts, themes and 3.0 looks as bytes: what files_door.rs answers and engine-binding's `LayoutBytes` and `ThemeBytes`
//! read, field by field in the order written here, an enum its place. Little endian, as wire.rs's: a text is its length
//! and UTF-8, a list its length, one that may be none a byte before it. A look's texts are UTF-16, which may be cut.
use youmo_scene::kt::OMap;
use youmo_scene::layout::check::{Finding, Report};
use youmo_scene::layout::model::*;
use youmo_scene::look::{self, BarBase, BoardBase, KeyFill, KeyPressed, ThemeLookFile, Units};
use youmo_scene::parsed::{Parsed, Problem};
use youmo_scene::pet::Pet;
use youmo_scene::theme::colors::{Argb, ColorExpr};
use youmo_scene::theme::model::{Picture, Style, SystemColors, Theme};
use youmo_scene::theme::selector::Selector;
use youmo_scene::theme::shape_path::Segment;
use youmo_scene::theme::svg_subset::Icon;
use youmo_scene::theme::values::{Border, Effect, Fill, Shadow, Shown, Value};

#[derive(Default)]
pub struct Out(pub Vec<u8>);

impl Out {
    pub fn tag(&mut self, v: u8) {
        self.0.push(v);
    }

    pub fn flag(&mut self, on: bool) {
        self.tag(on.into());
    }

    pub fn int(&mut self, v: i32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    pub fn number(&mut self, v: f64) {
        self.0.extend_from_slice(&v.to_bits().to_le_bytes());
    }

    fn len(&mut self, n: usize) {
        self.int(i32::try_from(n).expect("an answer too large"));
    }

    pub fn text(&mut self, s: &str) {
        self.len(s.len());
        self.0.extend_from_slice(s.as_bytes());
    }

    pub fn units(&mut self, u: &[u16]) {
        self.len(u.len());
        self.0.extend(u.iter().flat_map(|c| c.to_le_bytes()));
    }

    pub fn list<T>(
        &mut self,
        of: impl IntoIterator<Item = T, IntoIter: ExactSizeIterator>,
        one: impl Fn(&mut Self, T),
    ) {
        let of = of.into_iter();
        self.len(of.len());
        of.for_each(|v| one(self, v));
    }

    pub fn opt<T>(&mut self, v: Option<T>, one: impl Fn(&mut Self, T)) {
        self.flag(v.is_some());
        if let Some(v) = v {
            one(self, v);
        }
    }

    pub fn texts<S: AsRef<str>>(&mut self, of: impl IntoIterator<Item = S, IntoIter: ExactSizeIterator>) {
        self.list(of, |o, s| o.text(s.as_ref()));
    }

    pub fn text_opt(&mut self, s: Option<&String>) {
        self.opt(s, |o, s| o.text(s));
    }

    pub fn pairs<K: AsRef<str>>(&mut self, of: &[(K, String)]) {
        self.list(of, |o, (k, v)| {
            o.text(k.as_ref());
            o.text(v);
        });
    }

    fn line(&mut self, line: i32, id: &str) {
        self.int(line);
        self.text(id);
    }
}

/// 0 the value and its warnings, 1 what is wrong.
pub fn parsed<T>(o: &mut Out, p: Parsed<T>, one: impl Fn(&mut Out, &T)) {
    let problems = |o: &mut Out, l: &[Problem]| o.list(l, |o, p| o.line(p.line, &p.message));
    match p {
        Parsed::Ok { value, warnings } => {
            o.tag(0);
            one(o, &value);
            problems(o, &warnings);
        }
        Parsed::Failed(p) => {
            o.tag(1);
            problems(o, &p);
        }
    }
}

pub fn findings(o: &mut Out, l: &[Finding]) {
    o.list(l, |o, f| {
        o.line(f.line, &f.key);
        o.texts(&f.args);
    });
}

pub fn report(o: &mut Out, r: &Report) {
    findings(o, &r.errors);
    findings(o, &r.warnings);
    o.text_opt(r.family.as_ref());
    o.texts(&r.ims);
    o.texts(&r.pads);
    o.texts(&r.commits);
    o.text(&r.min_app);
    o.pairs(&r.tables);
}

pub fn layout(o: &mut Out, l: &Layout) {
    o.text(&l.id);
    o.text(&l.name);
    o.text(&l.family);
    o.number(l.columns);
    o.tag(l.on_split as u8);
    attrs(o, &l.defaults);
    o.list(&l.parts, |o, p| match p {
        Part::Include(i) => {
            o.tag(0);
            o.text(&i.src);
            when(o, i.condition.as_ref());
            o.int(i.line);
        }
        Part::Row(r) => {
            o.tag(1);
            row(o, r);
        }
    });
    o.flag(l.preview);
    o.flag(l.popups);
    o.text_opt(l.based_on.as_ref());
    o.opt(l.meta.as_ref(), |o, m| {
        for s in [&m.author, &m.version, &m.license, &m.min_app, &m.description] {
            o.text_opt(s.as_ref());
        }
    });
    o.opt(l.pads.as_ref(), |o, p| o.texts(p));
}

pub fn fragments(o: &mut Out, all: &OMap<String, Fragment>) {
    o.list(all, |o, (id, f)| {
        o.text(id);
        o.text(&f.id);
        attrs(o, &f.defaults);
        o.list(&f.rows, row);
    });
}

fn row(o: &mut Out, r: &Row) {
    o.text_opt(r.id.as_ref());
    for v in [r.indent, r.end_indent, r.height] {
        o.number(v);
    }
    when(o, r.condition.as_ref());
    o.tag(r.split as u8);
    attrs(o, &r.defaults);
    o.list(&r.cells, |o, c| match c {
        Cell::Key(k) => {
            o.tag(0);
            key(o, k);
        }
        Cell::Gap(g) => {
            o.tag(1);
            o.text_opt(g.id.as_ref());
            width(o, g.width);
            when(o, g.condition.as_ref());
            o.int(g.line);
        }
        Cell::Slot(s) => {
            o.tag(2);
            o.text_opt(s.id.as_ref());
            o.text(&s.kind);
            width(o, s.width);
            o.int(s.rows);
            o.tag(s.face as u8);
            o.text_opt(s.look.as_ref());
            o.texts(&s.classes);
            when(o, s.condition.as_ref());
            o.int(s.line);
            o.text_opt(s.list.as_ref());
            o.tag(s.direction as u8);
            o.int(s.show);
        }
    });
    o.int(r.line);
}

fn key(o: &mut Out, k: &Key) {
    o.text(&k.id);
    when(o, k.condition.as_ref());
    attrs(o, &k.attrs);
    o.opt(k.popup.as_ref(), popup);
    o.list(&k.menu, |o, m| {
        o.text(&m.label);
        o.text_opt(m.icon.as_ref());
        o.text(&m.action);
    });
    o.int(k.line);
    o.list(&k.variants, |o, v| {
        when(o, Some(&v.condition));
        attrs(o, &v.attrs);
        o.int(v.line);
    });
    o.opt(k.letters.as_ref(), |o, l| o.texts(&l.rows));
    o.opt(k.lean, Out::flag);
    o.opt(k.place, Out::int);
}

pub fn popup(o: &mut Out, p: &Popup) {
    o.text(&p.from);
    o.text_opt(p.preset.as_ref());
    o.list(&p.items, |o, (t, does)| {
        o.text(t);
        o.text_opt(does.as_ref());
    });
    o.pairs(&p.options);
}

fn when(o: &mut Out, c: Option<&Condition>) {
    o.opt(c, |o, c| {
        o.list(&c.any_of, |o, g| {
            o.list(g, |o, t| {
                o.text(&t.name);
                o.opt(t.values.as_ref(), |o, v| o.texts(v));
                o.flag(t.negated);
            });
        });
    });
}

fn width(o: &mut Out, w: Width) {
    o.opt(if let Width::Units(u) = w { Some(u) } else { None }, Out::number);
}

fn attrs(o: &mut Out, a: &KeyAttrs) {
    // most have few
    o.flag(*a != KeyAttrs::default());
    if *a == KeyAttrs::default() {
        return;
    }
    let shown = |o: &mut Out, t: &Option<Text>| {
        o.opt(t.as_ref(), |o, t| match t {
            Text::Literal(t) => {
                o.tag(0);
                o.text(t);
            }
            Text::Binding { name, arg } => {
                o.tag(1);
                o.text(name);
                o.text_opt(arg.as_ref());
            }
        });
    };
    o.opt(a.width, width);
    o.opt(a.rows, Out::int);
    shown(o, &a.label);
    shown(o, &a.alt);
    shown(o, &a.icon);
    o.text_opt(a.kind.as_ref());
    o.text_opt(a.role.as_ref());
    o.opt(a.classes.as_ref(), |o, c| o.texts(c));
    o.opt(a.text_size, Out::number);
    o.opt(a.compact_text_scale, Out::number);
    o.opt(a.bold, Out::flag);
    o.opt(a.face, |o, f| o.tag(f as u8));
    o.opt(a.margin, Out::flag);
    shown(o, &a.a11y);
    o.text_opt(a.sound.as_ref());
    shown(o, &a.badge);
    o.pairs(&a.actions);
    o.text_opt(a.shortcut.as_ref());
    o.opt(a.mark, Out::flag);
    o.opt(a.split_after, Out::flag);
}

pub fn theme(o: &mut Out, t: &Theme) {
    o.text(&t.name);
    o.flag(t.dark);
    o.text(&t.version);
    colors(o, &t.colors);
    o.list(t.styles.iter(), style);
    o.pairs(&t.fonts);
    o.pairs(&t.icons);
    o.opt(t.picture.as_ref(), picture);
    o.flag(t.variants.0);
    o.flag(t.variants.1);
    colors(o, &t.base_colors);
    o.opt(t.dark_colors.as_ref(), colors);
    o.opt(t.meta.as_ref(), |o, m| {
        for s in [&m.author, &m.version, &m.license, &m.min_app, &m.preview] {
            o.text_opt(s.as_ref());
        }
    });
    o.pairs(&t.sound_files);
    o.opt(t.dark_picture.as_ref(), picture);
    o.texts(&t.tinted_icons);
    o.opt(t.pet.as_ref(), pet);
    o.list(t.key_sounds.iter(), |o, k| {
        o.list(&k.selectors, selector);
        o.text(&k.file);
    });
}

fn colors(o: &mut Out, c: &OMap<String, Argb>) {
    o.list(c, |o, (n, c)| {
        o.text(n);
        o.int(c.0);
    });
}

fn picture(o: &mut Out, p: &Picture) {
    o.text(&p.src);
    o.number(p.brightness);
    o.number(p.blur_dp);
    o.pairs(&p.cuts);
    o.flag(p.animated);
}

fn pet(o: &mut Out, p: &Pet) {
    o.tag(p.place as u8);
    o.tag(p.align as u8);
    for v in [p.size_dp, p.offset_x_dp, p.offset_y_dp] {
        o.number(v);
    }
    o.list(&p.states, |o, (n, s)| {
        o.tag(*n as u8);
        o.text(&s.sheet);
        for v in [s.frames, s.columns, s.fps] {
            o.int(v);
        }
        o.flag(s.looped);
    });
}

fn style(o: &mut Out, s: &Style) {
    o.list(&s.selectors, selector);
    o.list(&s.values, |o, (n, v)| {
        o.text(n);
        value(o, v);
    });
    o.int(s.order);
    o.int(s.line);
}

fn selector(o: &mut Out, s: &Selector) {
    o.texts(&s.scenes);
    o.text(&s.widget);
    for t in [&s.board, &s.key, &s.star_role] {
        o.text_opt(t.as_ref());
    }
    for t in [&s.classes, &s.roles, &s.states] {
        o.texts(t);
    }
    o.text_opt(s.part.as_ref());
}

fn color(o: &mut Out, c: &ColorExpr) {
    match c {
        ColorExpr::Literal(c) => {
            o.tag(0);
            o.int(c.0);
        }
        ColorExpr::Ref(n) => {
            o.tag(1);
            o.text(n);
        }
        ColorExpr::Fn { name, args, percent } => {
            o.tag(2);
            o.text(name);
            o.list(args, color);
            o.number(*percent);
        }
        ColorExpr::System { name, fallback } => {
            o.tag(3);
            o.text(name);
            color(o, fallback);
        }
    }
}

fn shadow(o: &mut Out, s: &Shadow) {
    for v in [s.dx, s.dy, s.blur] {
        o.number(v);
    }
    o.opt(s.color.as_ref(), color);
}

fn border(o: &mut Out, b: &Border) {
    o.number(b.width);
    o.opt(b.color.as_ref(), color);
}

fn value(o: &mut Out, v: &Value) {
    match v {
        Value::OfShown(s) => {
            o.tag(0);
            match s {
                Shown::ImeName => o.tag(0),
                Shown::None => o.tag(1),
                Shown::Text(t) => {
                    o.tag(2);
                    o.text(t);
                }
                Shown::Icon(n) => {
                    o.tag(3);
                    o.text(n);
                }
            }
        }
        Value::OfPath(p) => {
            o.tag(1);
            segments(o, &p.segments);
        }
        Value::Percent(p) => {
            o.tag(2);
            o.number(*p);
        }
        Value::OfFill(f) => {
            o.tag(3);
            fill(o, f);
        }
        Value::OfColor(c) => {
            o.tag(4);
            color(o, c);
        }
        Value::OfRadius(r) => {
            o.tag(5);
            r.corners.iter().for_each(|c| o.number(*c));
            o.flag(r.half);
        }
        Value::OfInset(i) => {
            o.tag(6);
            for v in [i.top, i.right, i.bottom, i.left] {
                o.number(v);
            }
        }
        Value::OfShadow(s) => {
            o.tag(7);
            shadow(o, s);
        }
        Value::OfBorder(b) => {
            o.tag(8);
            border(o, b);
        }
        Value::Word(w) => {
            o.tag(9);
            o.text(w);
        }
        Value::Number(n) => {
            o.tag(10);
            o.number(*n);
        }
        Value::Flag(on) => {
            o.tag(11);
            o.flag(*on);
        }
        Value::OfTwin(t) => {
            o.tag(12);
            o.number(t.portrait);
            o.number(t.landscape);
        }
        Value::OfTransition(t) => {
            o.tag(13);
            o.line(t.ms, &t.easing);
        }
        Value::OfAppear(a) => {
            o.tag(14);
            o.line(a.ms, &a.kind);
        }
        Value::OfEffect(e) => {
            o.tag(15);
            o.opt(e.as_ref(), |o, e| match e {
                Effect::Ripple { file, radius, ms } => {
                    o.tag(0);
                    o.line(*ms, file);
                    o.number(*radius);
                }
                Effect::Particles { file, count, spread, ms } => {
                    o.tag(1);
                    o.line(*ms, file);
                    o.int(*count);
                    o.number(*spread);
                }
            });
        }
    }
}

fn fill(o: &mut Out, f: &Fill) {
    match f {
        Fill::Solid(c) => {
            o.tag(0);
            color(o, c);
        }
        Fill::Linear { angle, stops } => {
            o.tag(1);
            o.number(*angle);
            o.list(stops, |o, (c, at)| {
                color(o, c);
                o.number(*at);
            });
        }
        Fill::Image { file, insets, px_per_dp, fallback } => {
            o.tag(2);
            o.text(file);
            o.list(insets, |o, i| o.int(*i));
            o.int(*px_per_dp);
            o.opt(fallback.as_ref(), color);
        }
        Fill::Picture { blur_dp, brightness, over } => {
            o.tag(3);
            o.opt(*blur_dp, Out::number);
            o.opt(*brightness, Out::number);
            o.opt(over.as_ref(), color);
        }
    }
}

fn segments(o: &mut Out, all: &[Segment]) {
    let of = |o: &mut Out, tag: u8, v: &[f64]| {
        o.tag(tag);
        v.iter().for_each(|v| o.number(*v));
    };
    o.len(all.len());
    for s in all {
        match *s {
            Segment::Move(x, y) => of(o, 0, &[x, y]),
            Segment::Line(x, y) => of(o, 1, &[x, y]),
            Segment::Quad(a, b, x, y) => of(o, 2, &[a, b, x, y]),
            Segment::Cubic(a, b, c, d, x, y) => of(o, 3, &[a, b, c, d, x, y]),
            Segment::Close => of(o, 4, &[]),
        }
    }
}

pub fn icon(o: &mut Out, i: &Icon) {
    for v in [i.width, i.height, i.x, i.y] {
        o.number(v);
    }
    o.list(&i.paths, |o, p| {
        segments(o, &p.segments);
        o.flag(p.even_odd);
        o.number(p.alpha);
        o.opt(p.color, |o, c| o.int(c.0));
    });
}

pub fn look(o: &mut Out, f: &ThemeLookFile) {
    o.units(&f.name);
    o.flag(f.dark);
    let l = &f.look;
    l.palette.0.iter().for_each(|c| o.int(*c));
    o.opt(l.picture.as_ref(), |o, p| {
        o.units(&p.src);
        let crop = |o: &mut Out, c: &look::Crop| {
            o.units(&c.file);
            o.opt(c.crop_rect, |o, b| [b.left, b.top, b.right, b.bottom].into_iter().for_each(|v| o.int(v)));
            o.int(c.rotation);
        };
        crop(o, &p.portrait);
        o.opt(p.landscape.as_ref(), crop);
        o.int(p.brightness);
        o.int(p.blur_dp);
    });
    o.flag(l.base == BoardBase::Picture);
    match l.bar {
        BarBase::Transparent => o.tag(0),
        BarBase::Color => o.tag(1),
        BarBase::Picture { blur_dp, brightness } => {
            o.tag(2);
            o.int(blur_dp);
            o.int(brightness);
        }
    }
    let k = &l.keys;
    o.flag(k.blocks);
    for v in [k.radius_dp, k.border_dp, k.shadow_dp, k.gap.h, k.gap.v, k.gap.h_land, k.gap.v_land] {
        o.int(v);
    }
    o.flag(k.press == look::PressEffect::Ripple);
    for kind in [&k.letter, &k.function, &k.space, &k.enter] {
        key_fill(o, &kind.fill);
        pressed(o, &kind.pressed);
    }
    o.list(&k.overrides, |o, (n, v)| {
        o.units(n);
        o.opt(v.fill.as_ref(), key_fill);
        o.opt(v.pressed.as_ref(), pressed);
        o.flag(v.label == look::KeyLabel::Hide);
    });
    for font in [&l.text.key_font, &l.text.candidate_font] {
        o.opt(font.as_ref(), |o, f| o.units(f));
    }
    for v in [l.text.key_weight, l.text.candidate_weight, l.text.key_scale] {
        o.int(v);
    }
}

fn slice(o: &mut Out, s: &look::NineSlice) {
    o.units(&s.file);
    s.insets.iter().for_each(|i| o.int(*i));
    o.int(s.px_per_dp);
}

fn key_fill(o: &mut Out, f: &KeyFill) {
    match f {
        KeyFill::Color => o.tag(0),
        KeyFill::Image(s) => {
            o.tag(1);
            slice(o, s);
        }
        KeyFill::Picture { blur_dp, brightness } => {
            o.tag(2);
            o.int(*blur_dp);
            o.int(*brightness);
        }
    }
}

fn pressed(o: &mut Out, p: &KeyPressed) {
    match p {
        KeyPressed::Darken => o.tag(0),
        KeyPressed::Color(c) => {
            o.tag(1);
            o.int(*c);
        }
        KeyPressed::Image(s) => {
            o.tag(2);
            slice(o, s);
        }
    }
}

/// What Kotlin wrote as [Out] does. Err: not so written, or a value out of its range.
pub struct In<'a>(pub &'a [u8]);

type R<T> = Result<T, String>;

impl<'a> In<'a> {
    fn take(&mut self, n: usize) -> R<&'a [u8]> {
        let (a, rest) = self.0.split_at_checked(n).ok_or("cut short")?;
        self.0 = rest;
        Ok(a)
    }

    fn tag(&mut self) -> R<u8> {
        Ok(self.take(1)?[0])
    }

    pub fn flag(&mut self) -> R<bool> {
        Ok(self.tag()? != 0)
    }

    pub fn int(&mut self) -> R<i32> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().expect("four")))
    }

    fn len(&mut self) -> R<usize> {
        usize::try_from(self.int()?).map_err(|e| e.to_string())
    }

    pub fn text(&mut self) -> R<String> {
        let n = self.len()?;
        Ok(String::from_utf8_lossy(self.take(n)?).into_owned())
    }

    fn units(&mut self) -> R<Units> {
        let n = self.len()?.checked_mul(2).ok_or("too long")?;
        Ok(self.take(n)?.as_chunks().0.iter().map(|c| u16::from_le_bytes(*c)).collect())
    }

    pub fn list<T>(&mut self, one: impl Fn(&mut Self) -> R<T>) -> R<Vec<T>> {
        // nothing set aside for a length not yet believed
        (0..self.len()?).map(|_| one(self)).collect()
    }

    pub fn opt<T>(&mut self, one: impl Fn(&mut Self) -> R<T>) -> R<Option<T>> {
        if self.flag()? { one(self).map(Some) } else { Ok(None) }
    }

    pub fn texts(&mut self) -> R<OMap<String, String>> {
        self.list(|i| Ok((i.text()?, i.text()?)))
    }

    pub fn system(&mut self) -> R<SystemColors> {
        let colors = |i: &mut Self| i.list(|i| Ok((i.text()?, Argb(i.int()?))));
        Ok(SystemColors { light: colors(self)?, dark: colors(self)? })
    }

    pub fn look(&mut self) -> R<ThemeLookFile> {
        let (name, dark) = (self.units()?, self.flag()?);
        let mut palette = look::Palette([0; look::COLORS.len()]);
        for c in &mut palette.0 {
            *c = self.int()?;
        }
        let picture = self.opt(|i| {
            let crop = |i: &mut Self| {
                let file = i.units()?;
                let rect =
                    i.opt(|i| Ok(look::Box4 { left: i.int()?, top: i.int()?, right: i.int()?, bottom: i.int()? }))?;
                look::Crop::new(file, rect, i.int()?)
            };
            look::Picture::new(i.units()?, crop(i)?, i.opt(crop)?, i.int()?, i.int()?)
        })?;
        let base = if self.flag()? { BoardBase::Picture } else { BoardBase::Color };
        let bar = match self.tag()? {
            0 => BarBase::Transparent,
            1 => BarBase::Color,
            _ => BarBase::picture(self.int()?, self.int()?)?,
        };
        let keys = look::Keys {
            blocks: self.flag()?,
            radius_dp: self.int()?,
            border_dp: self.int()?,
            shadow_dp: self.int()?,
            gap: look::Gap::new(self.int()?, self.int()?, self.int()?, self.int()?)?,
            press: if self.flag()? { look::PressEffect::Ripple } else { look::PressEffect::Tint },
            letter: self.kind()?,
            function: self.kind()?,
            space: self.kind()?,
            enter: self.kind()?,
            overrides: self.list(|i| {
                let name = i.units()?;
                let (fill, pressed) = (i.opt(Self::key_fill)?, i.opt(Self::pressed)?);
                let label = if i.flag()? { look::KeyLabel::Hide } else { look::KeyLabel::Show };
                Ok((name, look::KeyOverride { fill, pressed, label }))
            })?,
        };
        let text = look::Text {
            key_font: self.opt(Self::units)?,
            candidate_font: self.opt(Self::units)?,
            key_weight: self.int()?,
            candidate_weight: self.int()?,
            key_scale: self.int()?,
        };
        let look = look::ThemeLook::new(palette, picture, base, bar, keys.checked()?, text.checked()?)?;
        Ok(ThemeLookFile { name, dark, look })
    }

    fn kind(&mut self) -> R<look::KindStyle> {
        Ok(look::KindStyle { fill: self.key_fill()?, pressed: self.pressed()? })
    }

    fn slice(&mut self) -> R<look::NineSlice> {
        let file = self.units()?;
        let insets = [self.int()?, self.int()?, self.int()?, self.int()?];
        Ok(look::NineSlice { file, insets, px_per_dp: self.int()? })
    }

    fn key_fill(&mut self) -> R<KeyFill> {
        match self.tag()? {
            0 => Ok(KeyFill::Color),
            1 => Ok(KeyFill::Image(self.slice()?)),
            _ => KeyFill::picture(self.int()?, self.int()?),
        }
    }

    fn pressed(&mut self) -> R<KeyPressed> {
        Ok(match self.tag()? {
            0 => KeyPressed::Darken,
            1 => KeyPressed::Color(self.int()?),
            _ => KeyPressed::Image(self.slice()?),
        })
    }
}
