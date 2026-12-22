// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::json::{self, Value};
use super::kernel::{MatrixKernel, Scalar, exp_f};
use super::matrix::Matrix;
use super::safetensors::Safetensors;
use crate::data::{DataError, Result, ensure};
use crate::text::{Text, u16s};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, OnceLock};

pub const PAD: u32 = 0;
pub const UNK: u32 = 1;
pub const BOS: u32 = 2;
/// Positions left for readings after the context: as long as most sentences typed at once.
pub const ROOM: usize = 24;
/// A [`Scorer`]'s node budget in floats (6 MB); past it only the steps of readings being scored are kept.
pub const KEPT_FLOATS: usize = 1_500_000;
/// Nodes whose denominators run at once.
pub const SUM_ROWS: usize = 32;
/// Tokens [`Scorer::read_next`] runs at a time.
pub const NEXT_STEP: usize = 8;
const EPS: f32 = 1e-5;
const MAX_LAYERS: usize = 64;
const MAX_DIM: f64 = (1 << 16) as f64;

/// `SentenceModel.Config`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    pub vocab: usize,
    pub layers: usize,
    pub heads: usize,
    pub width: usize,
    pub window: usize,
}

struct Norm {
    weight: Vec<f32>,
    bias: Vec<f32>,
}

struct Block<'a> {
    ln1: Norm,
    qkv: Matrix<'a>,
    qkv_bias: Vec<f32>,
    proj: Matrix<'a>,
    proj_bias: Vec<f32>,
    ln2: Norm,
    fc: Matrix<'a>,
    fc_bias: Vec<f32>,
    out: Matrix<'a>,
    out_bias: Vec<f32>,
}

/// `SentenceModel.Node`: `token` at `position` after its parent, with its keys and values per layer and its
/// output predicting the next token; the final norm and the softmax's log-denominator are filled once, when asked.
pub struct Node {
    parent: Option<Arc<Node>>,
    pub token: u32,
    pub position: usize,
    // layers × width each
    keys: Vec<f32>,
    values: Vec<f32>,
    out: Vec<f32>,
    normed: OnceLock<Vec<f32>>,
    log_sum: OnceLock<f32>,
}

impl Drop for Node {
    // a window-long chain dropped by recursion could run out of stack
    fn drop(&mut self) {
        let mut parent = self.parent.take();
        while let Some(p) = parent {
            match Arc::try_unwrap(p) {
                Ok(mut node) => parent = node.parent.take(),
                Err(_) => break,
            }
        }
    }
}

/// A node of [`SentenceModel::next_many`]'s batch, or one made before it.
#[derive(Clone)]
enum Link {
    Made(Arc<Node>),
    Batch(usize),
}

/// `SentenceModel.kt`: a character-level transformer LM in the chinese-ime-lm safetensors format. Text runs a
/// character at a time into a tree of [`Node`]s, so readings sharing a prefix run it once.
pub struct SentenceModel<'a> {
    config: Config,
    tok: Matrix<'a>,
    pos: Vec<f32>,
    blocks: Vec<Block<'a>>,
    ln_f: Norm,
    kernel: &'static dyn MatrixKernel,
    pub license: Text,
    /// Whose text the weights were trained on: travels with them.
    pub attribution: Text,
    // each one-unit token by its unit, sorted
    index: Vec<(u16, u32)>,
    bos: OnceLock<Arc<Node>>,
}

/// `sqrt` on a float as Kotlin's `kotlin.math.sqrt(Float)` takes it, through a double (correctly rounded either way).
#[inline(always)]
fn sqrt_f(x: f32) -> f32 {
    (x as f64).sqrt() as f32
}

/// `layerNorm`.
fn layer_norm(x: &[f32], norm: &Norm, out: &mut [f32]) {
    let n = norm.weight.len();
    let mut mean = 0f32;
    for &v in &x[..n] {
        mean += v;
    }
    mean /= n as f32;
    let mut variance = 0f32;
    for &v in &x[..n] {
        let d = v - mean;
        variance += d * d;
    }
    variance /= n as f32;
    let inv = 1.0 / sqrt_f(variance + EPS);
    for i in 0..n {
        out[i] = (x[i] - mean) * inv * norm.weight[i] + norm.bias[i];
    }
}

impl<'a> SentenceModel<'a> {
    pub fn config(&self) -> Config {
        self.config
    }

    pub fn window(&self) -> usize {
        self.config.window
    }

    /// `encode`: unknown characters (and any beyond the BMP) as `<unk>`.
    pub fn encode(&self, text: &[u16]) -> Vec<u32> {
        let mut out = Vec::with_capacity(text.len());
        let mut i = 0;
        while i < text.len() {
            let c = text[i];
            let pair = (0xD800..0xDC00).contains(&c) && i + 1 < text.len() && (0xDC00..0xE000).contains(&text[i + 1]);
            out.push(if pair { UNK } else { self.token(c) });
            i += if pair { 2 } else { 1 };
        }
        out
    }

    fn token(&self, c: u16) -> u32 {
        self.index.binary_search_by_key(&c, |t| t.0).map_or(UNK, |i| self.index[i].1)
    }

    /// `<bos>` run, with its denominator.
    fn bos(&self) -> &Arc<Node> {
        self.bos.get_or_init(|| {
            let n = self.next(None, BOS);
            self.log_sum(&n);
            n
        })
    }

    pub(crate) fn next(&self, parent: Option<Arc<Node>>, token: u32) -> Arc<Node> {
        self.next_many(&[parent], &[-1], &[token]).pop().unwrap()
    }

    /// `nextMany`: `tokens` after their parents at once, layer by layer, each weight matrix read once for all:
    /// the j-th after `parents[j]`, or after the `pending[j]`-th new node where that is 0 or more. A node holds the
    /// same floats whatever else runs with it, as every step works on one vector at a time.
    pub(crate) fn next_many(&self, parents: &[Option<Arc<Node>>], pending: &[i32], tokens: &[u32]) -> Vec<Arc<Node>> {
        let m = tokens.len();
        if m == 0 {
            return Vec::new();
        }
        let Config { layers, width, .. } = self.config;
        let mut links: Vec<Option<Link>> = Vec::with_capacity(m);
        let mut positions = Vec::with_capacity(m);
        let mut chains: Vec<Vec<Link>> = Vec::with_capacity(m);
        let mut outs = vec![0f32; m * width];
        for j in 0..m {
            let (link, position, chain) = if pending[j] >= 0 {
                let p = pending[j] as usize;
                let mut chain = chains[p].clone();
                chain.push(Link::Batch(p));
                (Some(Link::Batch(p)), positions[p] + 1, chain)
            } else if let Some(parent) = &parents[j] {
                let mut chain = Vec::with_capacity(parent.position + 1);
                let mut n = Some(parent);
                while let Some(node) = n {
                    chain.push(Link::Made(node.clone()));
                    n = node.parent.as_ref();
                }
                chain.reverse();
                (Some(Link::Made(parent.clone())), parent.position + 1, chain)
            } else {
                (None, 0, Vec::new())
            };
            assert!(position < self.config.window, "past the model's window");
            assert!((tokens[j] as usize) < self.config.vocab, "no token {}", tokens[j]);
            let x = &mut outs[j * width..(j + 1) * width];
            self.tok.row(tokens[j] as usize, x);
            for (i, v) in x.iter_mut().enumerate() {
                *v += self.pos[position * width + i];
            }
            links.push(link);
            positions.push(position);
            chains.push(chain);
        }
        let mut keys = vec![0f32; m * layers * width];
        let mut values = vec![0f32; m * layers * width];
        let mut y = vec![0f32; m * width];
        let mut qkv = vec![0f32; m * 3 * width];
        let mut hidden = vec![0f32; m * 4 * width];
        let mut add = vec![0f32; m * width];
        let mut one = vec![0f32; width];
        let mut att = vec![0f32; self.config.window];
        for (l, b) in self.blocks.iter().enumerate() {
            for j in 0..m {
                layer_norm(&outs[j * width..(j + 1) * width], &b.ln1, &mut y[j * width..(j + 1) * width]);
            }
            b.qkv.apply_many(&y, m, &b.qkv_bias, &mut qkv);
            // every new node's keys before any attends: a node may follow another of this batch
            for j in 0..m {
                let at = (j * layers + l) * width;
                keys[at..at + width].copy_from_slice(&qkv[j * 3 * width + width..j * 3 * width + 2 * width]);
                values[at..at + width].copy_from_slice(&qkv[j * 3 * width + 2 * width..(j + 1) * 3 * width]);
            }
            for j in 0..m {
                let own = (j * layers + l) * width;
                let mut ks: Vec<&[f32]> = Vec::with_capacity(chains[j].len() + 1);
                let mut vs: Vec<&[f32]> = Vec::with_capacity(chains[j].len() + 1);
                for link in &chains[j] {
                    match link {
                        Link::Made(n) => {
                            ks.push(&n.keys[l * width..(l + 1) * width]);
                            vs.push(&n.values[l * width..(l + 1) * width]);
                        }
                        Link::Batch(p) => {
                            let at = (p * layers + l) * width;
                            ks.push(&keys[at..at + width]);
                            vs.push(&values[at..at + width]);
                        }
                    }
                }
                ks.push(&keys[own..own + width]);
                vs.push(&values[own..own + width]);
                self.attend(&qkv[j * 3 * width..(j + 1) * 3 * width], &ks, &vs, &mut att, &mut one);
                y[j * width..(j + 1) * width].copy_from_slice(&one);
            }
            b.proj.times_many(&y, m, &mut add);
            for j in 0..m {
                let x = &mut outs[j * width..(j + 1) * width];
                for o in 0..width {
                    x[o] += add[j * width + o] + b.proj_bias[o];
                }
                layer_norm(x, &b.ln2, &mut y[j * width..(j + 1) * width]);
            }
            b.fc.apply_many(&y, m, &b.fc_bias, &mut hidden);
            self.kernel.gelu_all(&mut hidden[..m * 4 * width]);
            b.out.times_many(&hidden, m, &mut add);
            for j in 0..m {
                let x = &mut outs[j * width..(j + 1) * width];
                for o in 0..width {
                    x[o] += add[j * width + o] + b.out_bias[o];
                }
            }
        }
        let mut made: Vec<Arc<Node>> = Vec::with_capacity(m);
        for j in 0..m {
            let parent = match &links[j] {
                Some(Link::Made(n)) => Some(n.clone()),
                Some(Link::Batch(p)) => Some(made[*p].clone()),
                None => None,
            };
            let span = j * layers * width..(j + 1) * layers * width;
            made.push(Arc::new(Node {
                parent,
                token: tokens[j],
                position: positions[j],
                keys: keys[span.clone()].to_vec(),
                values: values[span].to_vec(),
                out: outs[j * width..(j + 1) * width].to_vec(),
                normed: OnceLock::new(),
                log_sum: OnceLock::new(),
            }));
        }
        made
    }

    /// `attend`: causal attention, `qkv`'s query over the keys and values of the chain and the node itself.
    fn attend(&self, qkv: &[f32], keys: &[&[f32]], values: &[&[f32]], att: &mut [f32], out: &mut [f32]) {
        let d = self.config.width / self.config.heads;
        let scale = 1.0 / sqrt_f(d as f32);
        out.fill(0.0);
        for h in 0..self.config.heads {
            let off = h * d;
            let mut max = f32::NEG_INFINITY;
            for (s, k) in keys.iter().enumerate() {
                let mut dot = 0f32;
                for i in off..off + d {
                    dot += qkv[i] * k[i];
                }
                att[s] = dot * scale;
                if att[s] > max {
                    max = att[s];
                }
            }
            let mut sum = 0f32;
            for a in &mut att[..keys.len()] {
                *a = exp_f(*a - max);
                sum += *a;
            }
            for (s, v) in values.iter().enumerate() {
                let a = att[s] / sum;
                for i in off..off + d {
                    out[i] += a * v[i];
                }
            }
        }
    }

    fn normed<'n>(&self, node: &'n Node) -> &'n [f32] {
        node.normed.get_or_init(|| {
            let mut out = vec![0f32; self.config.width];
            layer_norm(&node.out, &self.ln_f, &mut out);
            out
        })
    }

    /// `logit`: the log-probability of `token` after `node` before subtracting [`SentenceModel::log_sum`].
    pub fn logit(&self, node: &Node, token: u32) -> f32 {
        self.tok.dot(self.normed(node), token as usize)
    }

    /// `logSum`: the softmax's log-denominator after `node`, done once per node.
    pub fn log_sum(&self, node: &Arc<Node>) -> f32 {
        self.log_sums(std::slice::from_ref(node));
        *node.log_sum.get().unwrap()
    }

    /// `logSums`: [`SentenceModel::log_sum`] of each of `nodes` not yet summed, [`SUM_ROWS`] at a time.
    pub fn log_sums(&self, nodes: &[Arc<Node>]) {
        let mut seen = HashSet::new();
        let todo: Vec<&Arc<Node>> =
            nodes.iter().filter(|n| n.log_sum.get().is_none() && seen.insert(Arc::as_ptr(n) as usize)).collect();
        if todo.is_empty() {
            return;
        }
        let Config { width, vocab, .. } = self.config;
        let rows = todo.len().min(SUM_ROWS);
        // a thread's logits kept, as Kotlin's ThreadLocal work: a MiB zeroed anew each call is page faults; each
        // batch writes the rows it reads
        thread_local!(static LOGITS: std::cell::RefCell<Vec<f32>> = const { std::cell::RefCell::new(Vec::new()) });
        LOGITS.with_borrow_mut(|logits| {
            if logits.len() < rows * vocab {
                logits.resize(rows * vocab, 0.0);
            }
            let mut normed = vec![0f32; rows * width];
            let mut sums = vec![0f32; rows];
            for batch in todo.chunks(SUM_ROWS) {
                let m = batch.len();
                for (j, n) in batch.iter().enumerate() {
                    normed[j * width..(j + 1) * width].copy_from_slice(self.normed(n));
                }
                self.tok.times_many(&normed, m, logits);
                self.kernel.log_sums(logits, m, vocab, &mut sums);
                for (j, n) in batch.iter().enumerate() {
                    let _ = n.log_sum.set(sums[j]);
                }
            }
        });
    }

    pub fn log_prob(&self, node: &Arc<Node>, token: u32) -> f32 {
        self.logit(node, token) - self.log_sum(node)
    }

    /// A [`Scorer`]'s default `limit`: the steps kept within [`KEPT_FLOATS`], at a node's per-layer keys and
    /// values, its output and normed output.
    pub fn kept_limit(&self) -> usize {
        KEPT_FLOATS / (2 * self.config.layers * self.config.width + 2 * self.config.width)
    }

    /// A [`Scorer`] as the app makes one: [`ROOM`] after the context, [`SentenceModel::kept_limit`].
    pub fn scorer(&self, reads_next: bool) -> Scorer<'_, 'a> {
        Scorer::new(self, ROOM, self.kept_limit(), reads_next)
    }

    /// `load`: the weights as stored, int8 matrices multiplied on int8-rounded activations, what the app computes;
    /// with `unpack`, as floats, quicker for tools but not the app's numbers. An error if not a chinese-ime-lm v1
    /// model.
    pub fn load(bytes: &'a [u8], unpack: bool) -> Result<SentenceModel<'a>> {
        Self::load_with(bytes, unpack, &Scalar)
    }

    /// [`SentenceModel::load`] with the int8 products and the loops over floats on `kernel` (the app's SIMD one): the
    /// same bits as [`Scalar`].
    pub fn load_with(bytes: &'a [u8], unpack: bool, kernel: &'static dyn MatrixKernel) -> Result<SentenceModel<'a>> {
        let file = Safetensors::new(bytes)?;
        let meta = |k: &str| file.metadata.get(&u16s(k));
        ensure!(
            meta("format") == Some(&u16s("chinese-ime-lm")) && meta("version") == Some(&u16s("1")),
            "not a chinese-ime-lm v1 model"
        );
        let config = config(meta("config").ok_or_else(|| DataError("no config".into()))?)?;
        let vocab = json::parse(meta("vocab").ok_or_else(|| DataError("no vocab".into()))?).map_err(DataError)?;
        let vocab = vocab.as_array().ok_or_else(|| DataError("bad vocab".into()))?;
        // a unit named twice is its last token
        let mut units: BTreeMap<u16, u32> = BTreeMap::new();
        for (id, v) in vocab.iter().enumerate() {
            let s = v.as_string().ok_or_else(|| DataError("bad vocab".into()))?;
            if s.len() == 1 && id > BOS as usize {
                units.insert(s[0], id as u32);
            }
        }
        let index = units.into_iter().collect();
        ensure!(vocab.len() == config.vocab, "vocab is {}, config {}", vocab.len(), config.vocab);
        let w = config.width;
        let matrix = |name: &str, rows: usize, columns: usize| -> Result<Matrix<'a>> {
            let m = file.matrix(name, rows, columns, kernel)?;
            Ok(if unpack { m.unpacked() } else { m })
        };
        let norm = |name: &str| -> Result<Norm> {
            let weight = file.floats(&format!("{name}.weight"), &[w])?;
            Ok(Norm { weight, bias: file.floats(&format!("{name}.bias"), &[w])? })
        };
        let mut blocks = Vec::with_capacity(config.layers);
        for i in 0..config.layers {
            let p = format!("blocks.{i}.");
            let ln1 = norm(&format!("{p}ln1"))?;
            let qkv = matrix(&format!("{p}qkv.weight"), 3 * w, w)?;
            let qkv_bias = file.floats(&format!("{p}qkv.bias"), &[3 * w])?;
            let proj = matrix(&format!("{p}proj.weight"), w, w)?;
            let proj_bias = file.floats(&format!("{p}proj.bias"), &[w])?;
            let ln2 = norm(&format!("{p}ln2"))?;
            let fc = matrix(&format!("{p}fc.weight"), 4 * w, w)?;
            let fc_bias = file.floats(&format!("{p}fc.bias"), &[4 * w])?;
            let out = matrix(&format!("{p}out.weight"), w, 4 * w)?;
            let out_bias = file.floats(&format!("{p}out.bias"), &[w])?;
            blocks.push(Block { ln1, qkv, qkv_bias, proj, proj_bias, ln2, fc, fc_bias, out, out_bias });
        }
        let tok = matrix("tok.weight", config.vocab, w)?;
        let pos = file.floats("pos.weight", &[config.window, w])?;
        let ln_f = norm("ln_f")?;
        Ok(SentenceModel {
            config,
            tok,
            pos,
            blocks,
            ln_f,
            kernel,
            license: meta("license").cloned().unwrap_or_default(),
            attribution: meta("attribution").cloned().unwrap_or_default(),
            index,
            bos: OnceLock::new(),
        })
    }
}

/// `SentenceModel.config`.
fn config(text: &[u16]) -> Result<Config> {
    let json = json::parse(text).map_err(DataError)?;
    let Some(json) = json.as_object() else { return Err(DataError("bad config".into())) };
    let dim = |key: &str| -> Result<usize> {
        let Some(v) = json.get(&u16s(key)).and_then(Value::as_number) else {
            return Err(DataError(format!("no config {key}")));
        };
        ensure!((1.0..=MAX_DIM).contains(&v) && v == v.floor(), "bad config {key}");
        Ok(v as usize)
    };
    let config = Config {
        vocab: dim("vocab")?,
        layers: dim("n_layer")?,
        heads: dim("n_head")?,
        width: dim("n_embd")?,
        window: dim("context")?,
    };
    ensure!(
        config.width % config.heads == 0 && config.layers <= MAX_LAYERS && config.vocab > BOS as usize,
        "bad geometry"
    );
    Ok(config)
}

/// A token after `parent`, the logits summed up to it; its node run only once something follows it.
struct Step {
    parent: Arc<Node>,
    logits: f32,
    node: Option<Arc<Node>>,
}

/// `SentenceModel.Scorer`: scores readings after one context, a keystroke at a time. Nodes run are kept by
/// token prefix for the next reading, keystroke and continued context; what is kept changes the time only,
/// never a score. One thread's: the Kotlin scorer's read ahead on another thread is [`Scorer::read_next`] here.
pub struct Scorer<'m, 'a> {
    model: &'m SentenceModel<'a>,
    max_context: usize,
    limit: usize,
    // the chain from the start the context's tail moves to next, read ahead by [read_next]
    next: Option<Vec<Arc<Node>>>,
    context: Option<Text>,
    // the context read so far, a node per token after <bos>, and what remains to read
    chain: Vec<Arc<Node>>,
    target: Vec<u32>,
    // by the reading's tokens up to the step's
    kept: HashMap<Vec<u32>, Step>,
}

fn common(nodes: &[Arc<Node>], tokens: &[u32]) -> usize {
    nodes.iter().zip(tokens).take_while(|(n, t)| n.token == **t).count()
}

/// `shared`: leading positions all readings share, each adding the same denominator to every reading.
fn shared(tokens: &[Vec<u32>]) -> usize {
    let Some(shortest) = tokens.iter().map(Vec::len).min() else { return 0 };
    let mut common = 0;
    while common < shortest && tokens.iter().all(|t| t[common] == tokens[0][common]) {
        common += 1;
    }
    // the token after the common ones follows the same text in each, if each has one
    if common < shortest { common + 1 } else { common }
}

impl<'m, 'a> Scorer<'m, 'a> {
    /// `Scorer(room, limit, readsNext)`.
    pub fn new(model: &'m SentenceModel<'a>, room: usize, limit: usize, reads_next: bool) -> Self {
        Scorer {
            model,
            max_context: (model.config.window as i64 - 1 - room as i64).max(0) as usize,
            limit,
            next: reads_next.then(Vec::new),
            context: None,
            chain: Vec::new(),
            target: Vec::new(),
            kept: HashMap::new(),
        }
    }

    /// `score`: each reading's log-probability after `context` (as much as fits the window); -infinity for an
    /// empty one. `relative` drops what all share, enough to compare them. The new positions of all readings run
    /// together, as do their denominators.
    pub fn score<R: AsRef<[u16]>>(&mut self, context: &[u16], readings: &[R], relative: bool) -> Vec<f32> {
        let model = self.model;
        let first = self.start(context);
        // the last token is only read, not run: one more fits
        let room = model.config.window - first.position;
        let tokens: Vec<Vec<u32>> = readings
            .iter()
            .map(|r| {
                let mut t = model.encode(r.as_ref());
                t.truncate(room);
                t
            })
            .collect();
        if self.kept.len() > self.limit {
            self.keep_only(&tokens);
        }
        let shared = if relative { shared(&tokens) } else { 0 };
        let fresh = self.run_new(&first, &tokens);
        model.log_sums(&self.parents(&first, &tokens, shared, &fresh));
        let n = readings.len();
        let mut keys: Vec<Vec<u32>> = vec![Vec::new(); n];
        let mut at: Vec<Arc<Node>> = vec![first; n];
        let mut logits = vec![0f32; n];
        let mut denominators = vec![0f32; n];
        // a position at a time across the readings, each sum in the same order whatever was kept
        let longest = tokens.iter().map(Vec::len).max().unwrap_or(0);
        for t in 0..longest {
            for i in 0..n {
                let reading = &tokens[i];
                if t >= reading.len() {
                    continue;
                }
                keys[i].push(reading[t]);
                let sum = logits[i];
                let parent = &at[i];
                let step = self.kept.entry(keys[i].clone()).or_insert_with(|| Step {
                    parent: parent.clone(),
                    logits: sum + model.logit(parent, reading[t]),
                    node: None,
                });
                if step.node.is_none() {
                    step.node = fresh.get(&keys[i]).cloned();
                }
                if t >= shared {
                    // a denominator not summed is the Kotlin node's default 0
                    denominators[i] += step.parent.log_sum.get().copied().unwrap_or(0.0);
                }
                logits[i] = step.logits;
                if t + 1 < reading.len() {
                    at[i] = step.node.clone().expect("a step followed by another has its node");
                }
            }
        }
        (0..n).map(|i| if tokens[i].is_empty() { f32::NEG_INFINITY } else { logits[i] - denominators[i] }).collect()
    }

    /// `prewarm`: reads `context` ahead of the first key, as [`Scorer::score`] would.
    pub fn prewarm(&mut self, context: &[u16]) {
        self.start(context);
    }

    /// `readNext`: once the start `context`'s tail is read from will move within a quarter of what fits, reads
    /// the chain from where it moves to, [`NEXT_STEP`] tokens at a time until `stop` says so, so the commit that
    /// moves it reads only what it added. Changes the time, never a score.
    pub fn read_next(&mut self, context: &[u16], mut stop: impl FnMut() -> bool) {
        let model = self.model;
        if self.next.is_none() || self.context.as_deref() != Some(context) {
            return;
        }
        let tokens = model.encode(context);
        let Some(from) = next_start(&tokens, self.max_context, self.max_context.div_ceil(4)) else { return };
        let target = &tokens[from..];
        let next = self.next.as_mut().unwrap();
        loop {
            if stop() {
                return;
            }
            let have = common(next, target);
            next.truncate(have);
            let count = NEXT_STEP.min(target.len() - have);
            if count > 0 {
                let first = next.last().cloned().unwrap_or_else(|| model.bos().clone());
                let made =
                    model.next_many(&batch_parents(first, count), &batch_pending(count), &target[have..have + count]);
                next.extend(made);
            }
            if have + count == target.len() {
                return;
            }
        }
    }

    /// `runNew`: runs together the nodes the readings go through that are not kept: each reading's positions
    /// before its last token, by key.
    fn run_new(&self, first: &Arc<Node>, tokens: &[Vec<u32>]) -> HashMap<Vec<u32>, Arc<Node>> {
        let mut parents: Vec<Option<Arc<Node>>> = Vec::new();
        let mut pending: Vec<i32> = Vec::new();
        let mut run: Vec<u32> = Vec::new();
        let mut index: HashMap<Vec<u32>, usize> = HashMap::new();
        for reading in tokens {
            let mut parent = first.clone();
            let mut pending_parent = -1i32;
            let mut keys = Vec::new();
            for &token in &reading[..reading.len().saturating_sub(1)] {
                keys.push(token);
                if let Some(have) = self.kept.get(&keys).and_then(|s| s.node.clone()) {
                    parent = have;
                    pending_parent = -1;
                    continue;
                }
                pending_parent = match index.get(&keys) {
                    Some(&i) => i as i32,
                    None => {
                        parents.push(if pending_parent >= 0 { None } else { Some(parent.clone()) });
                        pending.push(pending_parent);
                        run.push(token);
                        index.insert(keys.clone(), run.len() - 1);
                        (run.len() - 1) as i32
                    }
                };
            }
        }
        let made = self.model.next_many(&parents, &pending, &run);
        index.into_iter().map(|(k, i)| (k, made[i].clone())).collect()
    }

    /// `parents`: the nodes whose denominators the scores add, each reading's parents from position `shared` on.
    fn parents(
        &self,
        first: &Arc<Node>,
        tokens: &[Vec<u32>],
        shared: usize,
        fresh: &HashMap<Vec<u32>, Arc<Node>>,
    ) -> Vec<Arc<Node>> {
        let mut needed = Vec::new();
        for reading in tokens {
            let mut parent = first.clone();
            let mut keys = Vec::new();
            for t in 0..reading.len() {
                if t >= shared {
                    needed.push(parent.clone());
                }
                if t + 1 < reading.len() {
                    keys.push(reading[t]);
                    parent = self.kept.get(&keys).and_then(|s| s.node.clone()).unwrap_or_else(|| fresh[&keys].clone());
                }
            }
        }
        needed
    }

    /// `start`: the node the readings follow, the context's new positions run together.
    fn start(&mut self, context: &[u16]) -> Arc<Node> {
        let model = self.model;
        if self.context.as_deref() != Some(context) {
            self.context = Some(context.to_vec());
            self.kept.clear();
            self.target = self.target_of(model.encode(context));
            let mut have = common(&self.chain, &self.target);
            if let Some(next) = &mut self.next {
                let ahead = common(next, &self.target);
                if ahead > have {
                    // the chain let go starts before any start to come: given up, not kept as a third
                    let taken = std::mem::take(next);
                    self.chain.clear();
                    *next = std::mem::replace(&mut self.chain, taken);
                    have = ahead;
                }
            }
            self.chain.truncate(have);
        }
        if self.chain.len() < self.target.len() {
            let from = self.chain.len();
            let count = self.target.len() - from;
            let first = self.chain.last().cloned().unwrap_or_else(|| model.bos().clone());
            let made = model.next_many(&batch_parents(first, count), &batch_pending(count), &self.target[from..]);
            self.chain.extend(made);
        }
        self.chain.last().cloned().unwrap_or_else(|| model.bos().clone())
    }

    /// `keepOnly`: drops steps none of the readings goes through.
    fn keep_only(&mut self, tokens: &[Vec<u32>]) {
        let mut needed = HashSet::new();
        for reading in tokens {
            for t in 1..=reading.len() {
                needed.insert(reading[..t].to_vec());
            }
        }
        self.kept.retain(|k, _| needed.contains(k));
    }

    /// `target`: the tail of the context to read, all of it if it fits; from the context alone, never from what
    /// was read before, so a pick does not depend on what was typed or scored earlier.
    fn target_of(&self, context: Vec<u32>) -> Vec<u32> {
        if context.len() <= self.max_context {
            context
        } else {
            context[tail_start(&context, self.max_context)..].to_vec()
        }
    }
}

/// A chain's next `count` tokens: the first after `first`, each other after the one before it in the batch.
fn batch_parents(first: Arc<Node>, count: usize) -> Vec<Option<Arc<Node>>> {
    let mut parents = vec![None; count];
    parents[0] = Some(first);
    parents
}

fn batch_pending(count: usize) -> Vec<i32> {
    (0..count as i32).map(|i| i - 1).collect()
}

/// `tailStart`: where `tokens` past `limit` are read from: of the starts leaving 1/2 to 3/4 of `limit`, the one
/// whose pair of tokens about it hashes highest, the last of equals.
pub fn tail_start(tokens: &[u32], limit: usize) -> usize {
    if tokens.len() <= limit {
        return 0;
    }
    if limit < 1 {
        return tokens.len();
    }
    highest(tokens, tokens.len() - longest(limit), tokens.len() - shortest(limit))
}

/// `nextStart`: the start [`tail_start`] moves to as tokens are added, if it moves within `within` of them and
/// that start's pair is already in `tokens`.
pub fn next_start(tokens: &[u32], limit: usize, within: usize) -> Option<usize> {
    if limit < 1 {
        return None;
    }
    let now = tail_start(tokens, limit);
    for size in tokens.len().max(limit) + 1..=tokens.len() + within {
        if size - shortest(limit) >= tokens.len() {
            return None;
        }
        let start = highest(tokens, size - longest(limit), size - shortest(limit));
        if start != now {
            return Some(start);
        }
    }
    None
}

fn shortest(limit: usize) -> usize {
    limit.div_ceil(2)
}

fn longest(limit: usize) -> usize {
    shortest(limit).max(3 * limit / 4)
}

fn highest(tokens: &[u32], from: usize, to: usize) -> usize {
    let mut best = None;
    let mut best_hash = 0u32;
    for p in from..=to {
        let h = cut_hash(tokens[p - 1], tokens[p]);
        if best.is_none() || h >= best_hash {
            best = Some(p);
            best_hash = h;
        }
    }
    best.unwrap()
}

/// murmur3's finaliser on the pair (ids are below 2^16).
fn cut_hash(a: u32, b: u32) -> u32 {
    let mut h = a << 16 | b;
    h = (h ^ (h >> 16)).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
    h ^ (h >> 16)
}
