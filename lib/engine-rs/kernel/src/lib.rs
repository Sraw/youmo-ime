// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `NativeMatrixKernel`: youmo-matrix's C++ kernel (`lib/handwriting/src/main/cpp/matrix-*.cpp`) as a
//! [`MatrixKernel`] for the Rust engine. The int8 products are integers, exact in any order, so every loop gives
//! [`Scalar`]'s bits; the float `times` sums in the scalar kernel's lane order with no fused multiply-add. A binding
//! passes [`Neon::best`] (or the CPU profile's choice) to `SentenceModel::load_with`.
//!
//! [`Scalar`]: youmo_engine::rerank::kernel::Scalar

#[cfg(target_arch = "aarch64")]
mod neon;
#[cfg(target_arch = "aarch64")]
mod sdot;

use youmo_engine::rerank::kernel::{self, MatrixKernel};

/// `NativeMatrixKernel.PORTABLE`, `MLAL` and `SDOT`: the integer loop of [`MatrixKernel::times_many_q8`]. The float
/// products do not depend on it: NEON's on every arm64 CPU, the scalar loop elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The int8 scalar loop as the compiler vectorises it: any CPU.
    Portable,
    /// ARMv8.0 NEON's widening multiplies, for several vectors at once (the Snapdragon 845).
    Mlal,
    /// ARMv8.2's int8 dot product, for column counts of 16s.
    Sdot,
}

impl Kind {
    /// The name the app's kernel goes by (`NativeMatrixKernel`'s, `Kernel`'s entries).
    pub fn name(self) -> &'static str {
        match self {
            Kind::Portable => "PORTABLE",
            Kind::Mlal => "MLAL",
            Kind::Sdot => "SDOT",
        }
    }

    /// The kind [name] names; none for a name of no kind.
    pub fn named(name: &str) -> Option<Kind> {
        [Kind::Portable, Kind::Mlal, Kind::Sdot].into_iter().find(|k| k.name() == name)
    }
}

/// The kernel, one per [`Kind`]: a [`Kind::Sdot`] one exists only where the CPU runs SDOT, so choosing it is sound.
pub struct Neon {
    kind: Kind,
}

static PORTABLE: Neon = Neon { kind: Kind::Portable };
#[cfg(target_arch = "aarch64")]
static MLAL: Neon = Neon { kind: Kind::Mlal };
#[cfg(target_arch = "aarch64")]
static SDOT: Neon = Neon { kind: Kind::Sdot };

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

impl Neon {
    /// `useKernel(kind, false)`: [`Kind::Sdot`] only where [`has_dotprod`], else [`Kind::Mlal`]; off arm64 always
    /// [`Kind::Portable`].
    pub fn of(kind: Kind) -> &'static Neon {
        // SAFETY: SDOT is taken only where the CPU reports it
        unsafe { Self::trusting(kind, false) }
    }

    /// `useKernel(kind, true)`: as [`Neon::of`], but [`Kind::Sdot`] also where the CPU does not report it.
    ///
    /// # Safety
    /// Every core this kernel may run on executes SDOT (the app's CPU profile ran its self-test on each).
    pub unsafe fn of_tested(kind: Kind) -> &'static Neon {
        // SAFETY: the caller's
        unsafe { Self::trusting(kind, true) }
    }

    unsafe fn trusting(kind: Kind, dotprod_allowed: bool) -> &'static Neon {
        #[cfg(target_arch = "aarch64")]
        {
            match kind {
                Kind::Sdot if dotprod_allowed || has_dotprod() => &SDOT,
                Kind::Sdot | Kind::Mlal => &MLAL,
                Kind::Portable => &PORTABLE,
            }
        }
        #[cfg(not(target_arch = "aarch64"))]
        {
            let _ = (kind, dotprod_allowed);
            &PORTABLE
        }
    }

    /// The best the CPU reports: `useKernel` before its first call.
    pub fn best() -> &'static Neon {
        Self::of(Kind::Sdot)
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// youmo-matrix's `dotsQ8`: `dots[v * rows + r]` = row `r` of `q` · vector `v` of `xq`, as
    /// [`kernel::dots_q8`] sums them. SDOT where set and the columns are 16s; else, for several vectors MLAL, unless an
    /// activation is -128 (quantize never gives one), whose square would overflow MLAL's int16; else the portable
    /// loop (on the Cortex-A75, MLAL runs one vector at 0.78× of it). Returns the loop that ran.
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
        kernel::dots_q8(q, columns, xq, m, rows, dots);
        Kind::Portable
    }
}

// a slice's length the loops below read up to: a product that wraps would pass the slicing and let them read past it
fn size(a: usize, b: usize) -> usize {
    a.checked_mul(b).expect("a matrix's size past usize")
}

impl MatrixKernel for Neon {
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
        kernel::times_many_q8_by(q, scales, rows, columns, x, m, y, |q, columns, xq, m, rows, dots| {
            self.dots_q8(q, columns, xq, m, rows, dots);
        });
    }
}
