// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The sentence models' int8 products in SIMD, as [`MatrixKernel`]s for the Rust engine: NEON and SDOT, which are
//! youmo-matrix's C++ kernel (`lib/handwriting/src/main/cpp/matrix-*.cpp`, the app's `NativeMatrixKernel`), and on
//! x86-64 SSE4.1, AVX2 and VNNI. The int8 products are integers, exact in any order, so every loop gives [`Scalar`]'s
//! bits; the float `times` sums in the scalar kernel's lane order with no fused multiply-add. A binding passes
//! [`Simd::best`] (or the CPU profile's choice) to `SentenceModel::load_with`.
//!
//! [`Scalar`]: youmo_engine::rerank::kernel::Scalar

#[cfg(target_arch = "aarch64")]
mod neon;
#[cfg(target_arch = "aarch64")]
mod sdot;
#[cfg(target_arch = "x86_64")]
mod x64;

use youmo_engine::rerank::kernel::{self, MatrixKernel};

/// The integer loop of [`MatrixKernel::times_many_q8`]; the first three are `NativeMatrixKernel`'s. The float products
/// do not depend on it: NEON's on every arm64 CPU, the scalar loop elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The int8 scalar loop as the compiler vectorises it: any CPU.
    Portable,
    /// ARMv8.0 NEON's widening multiplies, for several vectors at once (the Snapdragon 845).
    Mlal,
    /// ARMv8.2's int8 dot product, for column counts of 16s.
    Sdot,
    /// SSE4.1, on the x86-64 CPUs without AVX2.
    Sse41,
    /// AVX2: Intel's Core and Xeon since Haswell, its Pentium and Celeron since Tiger Lake, its small cores since
    /// Gracemont; AMD since Excavator and Zen.
    Avx2,
    /// The int8 dot product in AVX's encoding: Intel since Alder Lake, AMD since Zen 5.
    AvxVnni,
    /// The same in AVX-512's encoding, at 256 bits: Intel's Core of Ice Lake, Tiger Lake and Rocket Lake, its servers
    /// since Cascade Lake, AMD since Zen 4.
    Avx512Vnni,
}

impl Kind {
    /// Every kind, the running CPU's or not.
    pub const ALL: [Kind; 7] =
        [Kind::Portable, Kind::Mlal, Kind::Sdot, Kind::Sse41, Kind::Avx2, Kind::AvxVnni, Kind::Avx512Vnni];

    /// The best of this architecture's, what [`Simd::best`] starts from.
    pub const BEST: Kind = if cfg!(target_arch = "x86_64") { Kind::AvxVnni } else { Kind::Sdot };

    /// The name the app's kernel goes by (`NativeMatrixKernel`'s, `Kernel`'s entries), and x86-64's own.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Portable => "PORTABLE",
            Kind::Mlal => "MLAL",
            Kind::Sdot => "SDOT",
            Kind::Sse41 => "SSE41",
            Kind::Avx2 => "AVX2",
            Kind::AvxVnni => "AVX_VNNI",
            Kind::Avx512Vnni => "AVX512_VNNI",
        }
    }

    /// The kind [name] names; none for a name of no kind.
    pub fn named(name: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == name)
    }

    /// Whether this CPU runs it: for AVX's registers and AVX-512's the detection also asks the system (XGETBV) whether
    /// it saves them.
    pub fn runs(self) -> bool {
        match self {
            Kind::Portable => true,
            #[cfg(target_arch = "aarch64")]
            Kind::Mlal => true,
            Kind::Sdot => has_dotprod(),
            #[cfg(target_arch = "x86_64")]
            Kind::Sse41 => is_x86_feature_detected!("sse4.1"),
            #[cfg(target_arch = "x86_64")]
            Kind::Avx2 => is_x86_feature_detected!("avx2"),
            #[cfg(target_arch = "x86_64")]
            Kind::AvxVnni => Kind::Avx2.runs() && is_x86_feature_detected!("avxvnni"),
            #[cfg(target_arch = "x86_64")]
            Kind::Avx512Vnni => {
                Kind::Avx2.runs() && is_x86_feature_detected!("avx512vnni") && is_x86_feature_detected!("avx512vl")
            }
            _ => false,
        }
    }

    // what runs in its place where the CPU does not run it
    fn next(self) -> Kind {
        match self {
            Kind::Sdot => Kind::Mlal,
            Kind::AvxVnni => Kind::Avx512Vnni,
            Kind::Avx512Vnni => Kind::Avx2,
            Kind::Avx2 => Kind::Sse41,
            Kind::Sse41 | Kind::Mlal | Kind::Portable => Kind::Portable,
        }
    }
}

/// The kernel, one per [`Kind`]: one exists only where the CPU runs its loop, so choosing it is sound.
pub struct Simd {
    kind: Kind,
}

/// What a kernel's CPU has for the float formulas.
#[cfg(target_arch = "x86_64")]
enum Floats {
    Sse41,
    Avx2,
}

static KERNELS: [Simd; Kind::ALL.len()] = {
    let mut all = [const { Simd { kind: Kind::Portable } }; Kind::ALL.len()];
    let mut i = 0;
    while i < all.len() {
        all[Kind::ALL[i] as usize] = Simd { kind: Kind::ALL[i] };
        i += 1;
    }
    all
};

/// The CPU's `dotprod` (AT_HWCAP's ASIMDDP on Android and Linux).
pub fn has_dotprod() -> bool {
    #[cfg(target_arch = "aarch64")]
    {
        std::arch::is_aarch64_feature_detected!("dotprod")
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        false
    }
}

impl Simd {
    /// `useKernel(kind, false)`: [kind]'s kernel where the CPU runs it, else the next best of the same architecture's,
    /// [`Kind::Portable`] in the end and for another architecture's kind.
    pub fn of(kind: Kind) -> &'static Simd {
        let mut kind = kind;
        while !kind.runs() {
            kind = kind.next();
        }
        &KERNELS[kind as usize]
    }

    /// `useKernel(kind, true)`: as [`Simd::of`], but [`Kind::Sdot`] also where the CPU does not report it.
    ///
    /// # Safety
    /// Every core this kernel may run on executes SDOT (the app's CPU profile ran its self-test on each).
    pub unsafe fn of_tested(kind: Kind) -> &'static Simd {
        if cfg!(target_arch = "aarch64") && kind == Kind::Sdot { &KERNELS[kind as usize] } else { Self::of(kind) }
    }

    /// The best the CPU reports: `useKernel` before its first call.
    pub fn best() -> &'static Simd {
        Self::of(Kind::BEST)
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    #[cfg(target_arch = "x86_64")]
    fn floats(&self) -> Option<Floats> {
        match self.kind {
            Kind::AvxVnni | Kind::Avx512Vnni | Kind::Avx2 => Some(Floats::Avx2),
            Kind::Sse41 => Some(Floats::Sse41),
            _ => None,
        }
    }

    /// youmo-matrix's `dotsQ8`: `dots[v * rows + r]` = row `r` of `q` · vector `v` of `xq`, as
    /// [`kernel::dots_q8`] sums them. SDOT where set and the columns are 16s; else, for several vectors MLAL, unless an
    /// activation is -128 (quantize never gives one), whose square would overflow MLAL's int16; else the portable
    /// loop (on the Cortex-A75, MLAL runs one vector at 0.78× of it). x86-64's take any shape, SSE4.1 and AVX2 no -128
    /// either. Returns the loop that ran.
    pub fn dots_q8(&self, q: &[u8], columns: usize, xq: &[i8], m: usize, rows: usize, dots: &mut [i32]) -> Kind {
        let q = &q[..size(rows, columns)];
        let xq = &xq[..size(m, columns)];
        let dots = &mut dots[..size(m, rows)];
        #[cfg(target_arch = "aarch64")]
        {
            if self.kind == Kind::Sdot && columns.is_multiple_of(16) {
                // SAFETY: an SDOT kernel exists only where the CPU runs SDOT; the slices are the sizes it reads
                unsafe { sdot::dots(q, columns, xq, m, rows, dots) };
                return Kind::Sdot;
            }
            if self.kind != Kind::Portable && m >= 2 && !xq.contains(&i8::MIN) {
                // SAFETY: the slices are the sizes it reads; NEON is in every arm64 CPU
                unsafe { neon::dots_mlal(q, columns, xq, m, rows, dots) };
                return Kind::Mlal;
            }
        }
        #[cfg(target_arch = "x86_64")]
        {
            let run = match self.kind {
                Kind::AvxVnni => Some(x64::avx_vnni as unsafe fn(_, _, _, _, _, _)),
                Kind::Avx512Vnni => Some(x64::avx512_vnni as _),
                Kind::Avx2 if !xq.contains(&i8::MIN) => Some(x64::avx2 as _),
                Kind::Sse41 if !xq.contains(&i8::MIN) => Some(x64::sse41 as _),
                _ => None,
            };
            if let Some(run) = run {
                // SAFETY: a kind's kernel exists only where the CPU runs its loop; the slices are the sizes it reads
                unsafe { run(q, columns, xq, m, rows, dots) };
                return self.kind;
            }
        }
        kernel::dots_q8(q, columns, xq, m, rows, dots);
        Kind::Portable
    }
}

// a slice's length the loops below read up to: a product that wraps would pass the slicing and let them read past it
fn size(a: usize, b: usize) -> usize {
    a.checked_mul(b).expect("a matrix's size past usize")
}

impl MatrixKernel for Simd {
    fn times(&self, q: &[u8], scales: &[f32], rows: usize, columns: usize, x: &[f32], y: &mut [f32]) {
        self.times_many(q, scales, rows, columns, x, 1, y);
    }

    fn times_many(&self, q: &[u8], scales: &[f32], rows: usize, columns: usize, x: &[f32], m: usize, y: &mut [f32]) {
        let q = &q[..size(rows, columns)];
        let x = &x[..size(m, columns)];
        let y = &mut y[..size(m, rows)];
        let scales = &scales[..rows];
        #[cfg(target_arch = "aarch64")]
        {
            // SAFETY: the slices are the sizes it reads; NEON is in every arm64 CPU
            unsafe { neon::times_many(q, columns, x, m, rows, y) };
            for v in 0..m {
                for (y, &s) in y[v * rows..(v + 1) * rows].iter_mut().zip(scales) {
                    *y *= s;
                }
            }
        }
        #[cfg(not(target_arch = "aarch64"))]
        {
            for v in 0..m {
                kernel::Scalar.times(q, scales, rows, columns, &x[v * columns..], &mut y[v * rows..]);
            }
        }
    }

    fn times_many_q8(&self, q: &[u8], scales: &[f32], rows: usize, columns: usize, x: &[f32], m: usize, y: &mut [f32]) {
        let dots = |q: &[u8], columns, xq: &[i8], m, rows, dots: &mut [i32]| {
            self.dots_q8(q, columns, xq, m, rows, dots);
        };
        #[cfg(target_arch = "x86_64")]
        match self.floats() {
            // SAFETY: a kernel with these exists only where the CPU has them
            Some(Floats::Avx2) => return unsafe { x64::times_many_q8_avx2(q, scales, rows, columns, x, m, y, dots) },
            // SAFETY: a kernel with these exists only where the CPU has them
            Some(Floats::Sse41) => return unsafe { x64::times_many_q8_sse41(q, scales, rows, columns, x, m, y, dots) },
            None => {}
        }
        kernel::times_many_q8_by(q, scales, rows, columns, x, m, y, dots);
    }

    #[cfg(target_arch = "x86_64")]
    fn gelu_all(&self, x: &mut [f32]) {
        match self.floats() {
            // SAFETY: a kernel with these exists only where the CPU has them
            Some(Floats::Avx2) => unsafe { x64::gelu_all_avx2(x) },
            // SAFETY: a kernel with these exists only where the CPU has them
            Some(Floats::Sse41) => unsafe { x64::gelu_all_sse41(x) },
            None => kernel::gelu_all(x),
        }
    }

    #[cfg(target_arch = "x86_64")]
    fn log_sums(&self, logits: &[f32], m: usize, vocab: usize, out: &mut [f32]) {
        match self.floats() {
            // SAFETY: a kernel with these exists only where the CPU has them
            Some(Floats::Avx2) => unsafe { x64::log_sums_avx2(logits, m, vocab, out) },
            // SAFETY: a kernel with these exists only where the CPU has them
            Some(Floats::Sse41) => unsafe { x64::log_sums_sse41(logits, m, vocab, out) },
            None => kernel::log_sums_f(logits, m, vocab, out),
        }
    }
}
