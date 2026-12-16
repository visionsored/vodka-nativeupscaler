//! Rules for single programs, keyed by hash: what the general forms cannot give a program, and
//! what in its console code justifies the exception. The title is never updated, so a program's
//! code never changes and a rule here is for good. A rule belongs here when only that program
//! needs it; what many programs need is a rule of the translation itself.
//!
//! Three kinds of rule, each with the key available where it is consulted:
//!
//! - Replaced code ([`CODE`], [`SUN_TILE_PACK`], [`WATER_TAPS`]): a stretch of the program's GFX10 code is
//!   swapped for other GFX10 code before decoding (a program may have several such stretches),
//!   on a host of 32-lane waves or on every host as the rule says ([`replace_code`],
//!   consulted from [`crate::native::NativeProgram::patched_code`], which every translation
//!   path builds its IR from). What follows – IR, structurisation, lowering – then treats the
//!   program like any other. The key is the length and FNV-1a of the code, the only bytes
//!   that path holds. Code replaced to keep more in LDS than the title's build of the program
//!   allocates gets its LDS by the same key ([`LDS_BYTES`]).
//! - Lowering rules ([`Rules`], [`TABLE`]): what the lowering does differently for the
//!   program ([`rules`], entered in `emit` for every form tried). The key is the first 8
//!   bytes of the BLAKE3 hash of the container's `DXIL` part (the console code and its stage
//!   data): the 16 hex digits whose first 8 the `translate` tool prints as `~code` beside a
//!   container's `#hash`.
//!
//! - Rules by the program's own hash ([`Rule`], [`WHOLE`], [`IDLE_LDS_READS`], and the
//!   lowering lists [`ALIKE`], [`HALF_WAVE_LDS`], [`BATCHED_LANE_READS`], [`COUNTED_VIEWS`],
//!   [`CHOSEN_SAMPLERS`], [`OWN_BARRIERS`], [`ORDERED_VIEWS`], [`EXCHANGED_ADDS`],
//!   [`STRIPPED_GONE`]): a
//!   form chosen for the program in `emit`, or a lowering detail ([`rule`], [`idle_lds_reads`],
//!   [`lowering`], [`stripped_gone`]: the lists' analyses are general, the lists say for which
//!   programs they are on). The key is the hash a program is known by ([`hash`]): the first 16 hex digits of the BLAKE3 of
//!   its container, which the saved shaders, the logs and the crash reports name it with.
//!
//! Containers that differ only around the code share either of the first two keys, so such a
//! rule holds for each of them; a rule of the third kind is for the one container.

use crate::dxbc::{Container, FourCC};
use crate::ir::Reg;

/// A stretch of one program's code replaced by other code.
pub(crate) struct Code {
    /// The key: the length in bytes and the FNV-1a (64-bit) of the program's GFX10 code as
    /// stored, which is what is replaced. (Containers that differ only around the code share a
    /// rule.)
    pub len: usize,
    pub fnv: u64,
    /// The bytes replaced, `from..to`: `words`, then `s_nop` up to `to`.
    pub from: usize,
    pub to: usize,
    pub words: &'static [u32],
    /// Whether the rule holds on every host, or only on one of 32-lane waves (code that has
    /// no form there; a host with the console's waves runs the title's code as it is).
    pub every_host: bool,
}

/// The table.
pub(crate) const CODE: &[Code] = include!("by_hash/code.rs");

/// The replacement of CS_DefragHeap_ComputeRelocations' scan (0xcc..0x5dc), for the two builds
/// of the program in [`CODE`]: see the comment of the first.
const DEFRAG_SCAN: &[u32] = include!("by_hash/defrag_scan.rs");

// Adapted from @frizzynero (nerofrizzy/Whiskey v0.1.1), sun tiles in 2f03a2df10503cef.
// s20 holds the OR reduction read at 0xbe8. Keep its low nibble before the load at
// 0x1334 replaces s20. Nothing else uses s9 before the pack. s8 comes from s21 & 15
// or 2 via readfirstlane, so shifting and adding cannot carry between fields.
// Neither SCC result is read before the next shift at 0x1390. s46 feeds v23..v26
// for image_store at 0x13e4. Whether that view saturates to a byte is unverified.
const SUN_TILE_PACK: &[Code] = &[
    Code {
        len: 7424,
        fnv: 0x7c6d_ae8c_1b0c_607b,
        from: 0x1330,
        to: 0x1334,
        words: &[0x8709_8F14], // s_and_b32 s9, s20, 15
        every_host: true,
    },
    Code {
        len: 7424,
        fnv: 0x7c6d_ae8c_1b0c_607b,
        from: 0x1354,
        to: 0x1358,
        words: &[0x98AE_0809], // s_lshl4_add_u32 s46, s9, s8
        every_host: true,
    },
];

// Only the matching program's feed_code digest depends on this experiment.
fn sun_tile_pack() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| sun_tile_requested(std::env::var("LARP_SUN_TILE_PACK").ok().as_deref()))
}

fn sun_tile_requested(value: Option<&str>) -> bool {
    value == Some("1")
}

// Private A/B for CS_TemporalResolve2_Water, adapted from PoolBoyVI's VODKA #1285.
// The 3x3 temporal search uses all four projected taps even when only store zero
// survives. Reuse the existing s96 (half = 1, full = 0). As in #1285, the
// v_nop at 0x114 can set SCC before 0x118 replaces it. The next writer after
// the loop index is at 0x1e0, before its reader at 0x1e8. Preserve s74 and
// the loop back-edge. This experiment leaves the one/four-store split intact.
const WATER_TAPS: &[Code] = &[
    Code {
        len: 78528,
        fnv: 0x50dd_1599_dd20_8467,
        from: 0x114,
        to: 0x118,
        every_host: true,
        words: &[0x8F59_8160], // s_lshl_b32 s89, s96, 1
    },
    Code {
        len: 78528,
        fnv: 0x50dd_1599_dd20_8467,
        from: 0x1d8,
        to: 0x1dc,
        every_host: true,
        words: &[0x9302_594A], // s_mul_i32 s2, s74, s89
    },
];

fn water_taps_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_WATER_TAPS").ok().as_deref() == Some("1"))
}

fn water_tap_rules(
    len: usize,
    fnv: u64,
    enabled: impl Fn() -> bool,
) -> impl Iterator<Item = &'static Code> {
    WATER_TAPS
        .iter()
        .filter(move |r| r.len == len && r.fnv == fnv && enabled())
}

// The uploaded 1.0.2.1 CS_TAA2_Sharpen program (5d95d7d0aba73426).
// The GFX10 instructions and their translated DXIL agree: the native
// five-tap filter computes a negative lobe from -(0.125 + 0.075 * title
// strength) * sqrt(local contrast ratio). Preserve all sampling, exposure,
// alpha and store math. Only the two inline float literals change.
// Exact code length and FNV key, as for all other code rules.
const TAAU_SHARP_SOFT: &[Code] = &[
    Code {
        len: 768, fnv: 0xb303_3842_acf0_677b,
        from: 0x1ec, to: 0x1f0, words: &[0xbdcc_cccd], // -0.10
        every_host: true,
    },
    Code {
        len: 768, fnv: 0xb303_3842_acf0_677b,
        from: 0x20c, to: 0x210, words: &[0xbd4c_cccd], // -0.05
        every_host: true,
    },
];

// The original filter already modulates its lobe by local contrast. This
// profile increases the base response but reduces its slope: for a title
// strength in [0,1] the peak magnitude is 0.195, below stock's 0.20.
// Do not change the exposure, alpha or neighborhood reads.
const TAAU_SHARP_CRISP: &[Code] = &[
    Code {
        len: 768, fnv: 0xb303_3842_acf0_677b,
        from: 0x1ec, to: 0x1f0, words: &[0xbe19_999a], // -0.15
        every_host: true,
    },
    Code {
        len: 768, fnv: 0xb303_3842_acf0_677b,
        from: 0x20c, to: 0x210, words: &[0xbd38_51ec], // -0.045
        every_host: true,
    },
];

// V0.10: bounded contrast-adaptive native sharpening. Replace the
// title-strength-dependent negative lobe by -0.21 * saturate(min/max).
// The original square root is replaced by a clamped multiply of the
// original ratio operands; this attenuates high-contrast edges more
// than sqrt, while stronger near flat regions. The denominator
// 1+4*lobe is at least 0.16 for a finite input; exposure, alpha,
// neighboring samples and the existing store remain unchanged.
const TAAU_SHARP_DETAIL: &[Code] = &[
    Code { len: 768, fnv: 0xb3033842acf0677b, from: 0x1ec, to: 0x1f0, words: &[0xbe570a3d], every_host: true },
    Code { len: 768, fnv: 0xb3033842acf0677b, from: 0x20c, to: 0x210, words: &[0x00000000], every_host: true },
    Code { len: 768, fnv: 0xb3033842acf0677b, from: 0x21c, to: 0x224, words: &[0xd5078012, 0x00022912], every_host: true },
];

// V0.11: use the native shader's original square-root contrast response
// with an explicit bounded peak. V0.10's linear ratio strongly suppresses
// mid-contrast details. The sqrt curve restores those details without a new
// pass, extra taps, history surfaces, or a stronger peak than V0.10.
// The original exposure/alpha processing and all resource bindings stay intact.
// Only the two proven float literals are changed; the original contrast
// instruction is deliberately retained. Visual validation is still required.
macro_rules! taau_clarity {
    ($bits:expr) => {
        &[
            Code { len: 768, fnv: 0xb3033842acf0677b, from: 0x1ec, to: 0x1f0, words: &[$bits], every_host: true },
            Code { len: 768, fnv: 0xb3033842acf0677b, from: 0x20c, to: 0x210, words: &[0], every_host: true },
        ]
    };
}
const TAAU_CLARITY_0: &[Code] = taau_clarity!(0x00000000);
const TAAU_CLARITY_25: &[Code] = taau_clarity!(0xbe0f5c29);
const TAAU_CLARITY_50: &[Code] = taau_clarity!(0xbe333333);
const TAAU_CLARITY_75: &[Code] = taau_clarity!(0xbe4ccccd);
const TAAU_CLARITY_100: &[Code] = taau_clarity!(0xbe570a3d);

// This is launch-time, not a live control. Require the explicit native-only
// launch override so a normal DLSS/FSR/XeSS run cannot select the code rules.
fn native_taau_launch() -> bool {
    static NATIVE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *NATIVE.get_or_init(|| std::env::var("LARP_UPSCALER").ok()
        .is_some_and(|v| v.trim().eq_ignore_ascii_case("off")))
}

fn taau_sharp_profile() -> &'static [Code] {
    static RULES: std::sync::OnceLock<&'static [Code]> = std::sync::OnceLock::new();
    RULES.get_or_init(|| {
        if !native_taau_launch() {
            return &[];
        }
        let profile = std::env::var("VODKA_TAAU_NATIVE_SHARPEN").ok();
        select_taau_sharp(profile.as_deref())
    })
}

fn select_taau_sharp(value: Option<&str>) -> &'static [Code] {
    match value {
        Some("soft") => TAAU_SHARP_SOFT,
        Some("crisp") => TAAU_SHARP_CRISP,
        Some("detail") => TAAU_SHARP_DETAIL,
        Some("clarity-0") => TAAU_CLARITY_0,
        Some("clarity-25") => TAAU_CLARITY_25,
        Some("clarity-50") => TAAU_CLARITY_50,
        Some("clarity-75") => TAAU_CLARITY_75,
        Some("clarity-100") => TAAU_CLARITY_100,
        _ => &[],
    }
}

fn taau_sharp_rules(len: usize, fnv: u64, rules: &'static [Code]) -> impl Iterator<Item = &'static Code> {
    rules.iter().filter(move |r| r.len == len && r.fnv == fnv)
}

// Both 1.0.2.1 CS_TAA2_Resolve variants have the same guarded blend:
// b = clamp(lerp(b_original, 0.98 * bound, rejection_branch), 0, bound)
// (the clamp orders its endpoints when bound is negative). The first color
// candidate derives from the current neighborhood; the second uses the
// reprojected, neighborhood-clipped sample. This experiment reduces the
// upper blend in that branch only. Do not alter history texture layouts,
// motion vectors, exposure, statistics, entity masks or the UAV stores.
const TAAU_HISTORY_RESPONSIVE: &[Code] = &[
    Code {
        len: 15616, fnv: 0x6a1b_6cf6_1f31_01fe,
        from: 0x363c, to: 0x3640, words: &[0x3f66_6666], // 0.90 instead of 0.98
        every_host: true,
    },
    Code {
        len: 7552, fnv: 0x259c_bf58_68b3_b5da,
        from: 0x16bc, to: 0x16c0, words: &[0x3f66_6666],
        every_host: true,
    },
];

#[cfg(test)]
fn taau_history_rules(len: usize, fnv: u64, enabled: bool) -> impl Iterator<Item = &'static Code> {
    TAAU_HISTORY_RESPONSIVE.iter().filter(move |r| enabled && r.len == len && r.fnv == fnv)
}

// V0.7: spatial reconstruction of PS_TAA2_SpatialUpscale. The five
// bilinear taps implement a normalized separable cubic (a=-0.5). Update
// both axes and all four coefficients together to a=-1. No extra reads;
// positions, central-tap interpolation and the original normalization
// remain in place. Opt-in because negative lobes can ring at edges.
const TAAU_SPATIAL_DETAIL: &[Code] = &[
    Code { len: 768, fnv: 0xc0a208da32de12e2, from: 0x94, to: 0x98, words: &[0x0e0c00f2], every_host: true },
    Code { len: 768, fnv: 0xc0a208da32de12e2, from: 0xa8, to: 0xac, words: &[0x40000000], every_host: true },
    Code { len: 768, fnv: 0xc0a208da32de12e2, from: 0xb8, to: 0xbc, words: &[0x8c1e0100], every_host: true },
    Code { len: 768, fnv: 0xc0a208da32de12e2, from: 0xc4, to: 0xc8, words: &[0x3f800000], every_host: true },
    Code { len: 768, fnv: 0xc0a208da32de12e2, from: 0x11c, to: 0x120, words: &[0x0e2c14f2], every_host: true },
    Code { len: 768, fnv: 0xc0a208da32de12e2, from: 0x12c, to: 0x130, words: &[0x8c42150a], every_host: true },
    Code { len: 768, fnv: 0xc0a208da32de12e2, from: 0x150, to: 0x154, words: &[0x40000000], every_host: true },
    Code { len: 768, fnv: 0xc0a208da32de12e2, from: 0x16c, to: 0x170, words: &[0x3f800000], every_host: true },
];

fn taau_spatial_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| native_taau_launch()
        && std::env::var("VODKA_TAAU_RECONSTRUCTION").as_deref() == Ok("detail"))
}

fn taau_spatial_rules(len: usize, fnv: u64, enabled: bool) -> impl Iterator<Item = &'static Code> {
    TAAU_SPATIAL_DETAIL.iter().filter(move |r| enabled && r.len == len && r.fnv == fnv)
}

// V0.8: a separate detail-biased setting for the guarded blend from
// V0.4. Keep every rejection test, bound, and stored history intact.
const TAAU_HISTORY_DETAIL: &[Code] = &[
    Code { len: 15616, fnv: 0x6a1b6cf61f3101fe, from: 0x363c, to: 0x3640, words: &[0x3f59999a], every_host: true },
    Code { len: 7552, fnv: 0x259cbf5868b3b5da, from: 0x16bc, to: 0x16c0, words: &[0x3f59999a], every_host: true },
];

// V0.12: confidence-gated temporal resolve. Verified against both original
// GFX10 instruction streams. Let q be the existing product of two saturated
// agreement gates, t the existing branch factor, b0 the title's q-dependent
// blend, and B the existing final bound. Instead of pulling b0 toward a
// fixed fraction of B using t alone, pull toward B using saturate(t*q).
// The original med3(0,B,...) and subsequent RGB blend remain untouched.
// Thus low agreement cannot promote the bound through this path; the
// title's own b0 still determines the baseline, and high agreement can
// preserve more history. This does not invent a new motion/depth signal.
//
// Use the space of the original literal FMA to delay the b0 FMA and encode
// a subtraction from B. All ranges have identical byte lengths; there are
// no direct branch targets into them. Only the dead-after-use factor
// (v8 / v34) is overwritten, within the original EXEC-controlled branch.
// No new VGPRs, descriptors, texture reads, surfaces, or dispatches.
const TAAU_HISTORY_ADAPTIVE: &[Code] = &[
    // 15616-byte resolve: q=v10, t=v8, B=v9, b0=v10.
    // Replace b0 FMA with saturated t*q; q survives until the moved FMA.
    Code { len: 15616, fnv: 0x6a1b6cf61f3101fe, from: 0x361c, to: 0x3624,
        words: &[0xd5078008, 0x00021508], every_host: true },
    // Moved original b0 FMA, then v_sub_f32 v19, v9, v10.
    Code { len: 15616, fnv: 0x6a1b6cf61f3101fe, from: 0x3634, to: 0x3640,
        words: &[0xd54b000a, 0x0072310a, 0x08261509], every_host: true },
    // 7552-byte resolve: q=v7, t=v34, B=v38, b0=v7.
    Code { len: 7552, fnv: 0x259cbf5868b3b5da, from: 0x169c, to: 0x16a4,
        words: &[0xd5078022, 0x00020f22], every_host: true },
    // Moved b0 FMA must precede the original overwrite of v13.
    // Preserve the original v13 subtraction and v23 FMAC in order.
    // Finally v_sub_f32 v12, v38, v7 (the original FMAC consumes it).
    Code { len: 7552, fnv: 0x259cbf5868b3b5da, from: 0x16ac, to: 0x16c0,
        words: &[0xd54b0007, 0x00421b07, 0x081a2919, 0x562e2326, 0x08180f26], every_host: true },
];

fn select_taau_history(value: Option<&str>) -> &'static [Code] {
    match value {
        Some("responsive") => TAAU_HISTORY_RESPONSIVE,
        Some("detail") => TAAU_HISTORY_DETAIL,
        Some("adaptive") => TAAU_HISTORY_ADAPTIVE,
        _ => &[],
    }
}

fn taau_history_profile() -> &'static [Code] {
    static RULES: std::sync::OnceLock<&'static [Code]> = std::sync::OnceLock::new();
    RULES.get_or_init(|| {
        if !native_taau_launch() {
            return &[];
        }
        let profile = std::env::var("VODKA_TAAU_HISTORY").ok();
        select_taau_history(profile.as_deref())
    })
}

fn taau_selected_history_rules(len: usize, fnv: u64, rules: &'static [Code]) -> impl Iterator<Item = &'static Code> {
    rules.iter().filter(move |r| r.len == len && r.fnv == fnv)
}

// V0.9: reprojected subpixel reconstruction in both CS_TAA2_Resolve
// variants uses the same five-tap cubic kernel. Change both axes to a=-1,
// retaining the original coordinate calculation, normalization, and
// later neighborhood clipping. Independent from the spatial output pass
// and temporal blend. Can increase ringing or shimmer; validate in motion.
const TAAU_SUBPIXEL_DETAIL: &[Code] = &[
    Code { len: 7552, fnv: 0x259cbf5868b3b5da, from: 0xc78, to: 0xc7c, words: &[0x40000000], every_host: true },
    Code { len: 7552, fnv: 0x259cbf5868b3b5da, from: 0xc84, to: 0xc88, words: &[0x8ca24522], every_host: true },
    Code { len: 7552, fnv: 0x259cbf5868b3b5da, from: 0xc88, to: 0xc8c, words: &[0x0e4444f2], every_host: true },
    Code { len: 7552, fnv: 0x259cbf5868b3b5da, from: 0xc90, to: 0xc94, words: &[0x40000000], every_host: true },
    Code { len: 7552, fnv: 0x259cbf5868b3b5da, from: 0xc9c, to: 0xca0, words: &[0x3f800000], every_host: true },
    Code { len: 7552, fnv: 0x259cbf5868b3b5da, from: 0xca4, to: 0xca8, words: &[0x8caa4723], every_host: true },
    Code { len: 7552, fnv: 0x259cbf5868b3b5da, from: 0xcbc, to: 0xcc0, words: &[0x3f800000], every_host: true },
    Code { len: 7552, fnv: 0x259cbf5868b3b5da, from: 0xcc8, to: 0xccc, words: &[0x0e4646f2], every_host: true },
    Code { len: 15616, fnv: 0x6a1b6cf61f3101fe, from: 0x2c08, to: 0x2c0c, words: &[0x40000000], every_host: true },
    Code { len: 15616, fnv: 0x6a1b6cf61f3101fe, from: 0x2c14, to: 0x2c18, words: &[0x40000000], every_host: true },
    Code { len: 15616, fnv: 0x6a1b6cf61f3101fe, from: 0x2c1c, to: 0x2c20, words: &[0x8cb63f1f], every_host: true },
    Code { len: 15616, fnv: 0x6a1b6cf61f3101fe, from: 0x2c24, to: 0x2c28, words: &[0x8cc64120], every_host: true },
    Code { len: 15616, fnv: 0x6a1b6cf61f3101fe, from: 0x2c30, to: 0x2c34, words: &[0x3f800000], every_host: true },
    Code { len: 15616, fnv: 0x6a1b6cf61f3101fe, from: 0x2c44, to: 0x2c48, words: &[0x3f800000], every_host: true },
    Code { len: 15616, fnv: 0x6a1b6cf61f3101fe, from: 0x2c50, to: 0x2c54, words: &[0x0e4040f2], every_host: true },
    Code { len: 15616, fnv: 0x6a1b6cf61f3101fe, from: 0x2c54, to: 0x2c58, words: &[0x0e3e3ef2], every_host: true },
];

fn taau_subpixel_enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| native_taau_launch()
        && std::env::var("VODKA_TAAU_SUBPIXEL").as_deref() == Ok("detail"))
}

fn taau_subpixel_rules(len: usize, fnv: u64, enabled: bool) -> impl Iterator<Item = &'static Code> {
    TAAU_SUBPIXEL_DETAIL.iter().filter(move |r| enabled && r.len == len && r.fnv == fnv)
}

const S_NOP: u32 = 0xBF80_0000;

/// The rules for a program's GFX10 code as stored, on this host, in the table's
/// order: a program may have several, each a stretch of its own.
pub(super) fn code_rules(code: &[u8]) -> impl Iterator<Item = &'static Code> {
    code_rules_for(code.len(), code_key(code))
}

fn code_rules_for(len: usize, fnv: u64) -> impl Iterator<Item = &'static Code> {
    code_rules_with(len, fnv, sun_tile_pack)
        .chain(water_tap_rules(len, fnv, water_taps_enabled))
        .chain(native_taau_rules(len, fnv))
}

fn native_taau_rules(len: usize, fnv: u64) -> impl Iterator<Item = &'static Code> {
    taau_sharp_rules(len, fnv, taau_sharp_profile())
        .chain(taau_selected_history_rules(len, fnv, taau_history_profile()))
        .chain(taau_spatial_rules(len, fnv, taau_spatial_enabled()))
        .chain(taau_subpixel_rules(len, fnv, taau_subpixel_enabled()))
}

/// The active native TAAU rules for this original container, including
/// those served from a warm translation cache. Used only for targeted logs.
pub fn native_taau_rule_count(container: &[u8]) -> usize {
    if !native_taau_launch() {
        return 0;
    }
    let Ok(c) = Container::parse(container) else { return 0 };
    super::translated_program(&c).map_or(0, |p| {
        native_taau_rules(p.code.len(), code_key(&p.code)).count()
    })
}

fn code_rules_with(
    len: usize,
    fnv: u64,
    sun_pack: impl Fn() -> bool,
) -> impl Iterator<Item = &'static Code> {
    let matches = move |r: &&Code| r.len == len && r.fnv == fnv;
    let sun = SUN_TILE_PACK
        .iter()
        .filter(move |r| matches(r) && sun_pack());
    CODE.iter()
        .filter(matches)
        .chain(sun)
        .filter(|r| r.every_host || super::host_uses_wave32())
}

/// Apply the active rules to the program's GFX10 code as stored.
pub(crate) fn replace_code(code: &mut [u8]) {
    let rules: Vec<&Code> = code_rules(code).collect();
    apply_code_rules(code, rules);
}

fn apply_code_rules(code: &mut [u8], rules: impl IntoIterator<Item = &'static Code>) {
    for rule in rules {
        let words = rule.words.iter().copied().chain(std::iter::repeat(S_NOP));
        for (at, word) in (rule.from..rule.to).step_by(4).zip(words) {
            code[at..at + 4].copy_from_slice(&word.to_le_bytes());
        }
    }
}

/// The FNV-1a (64-bit) of a program's code as stored: with the code's length, the key of a
/// [`Code`] rule.
pub fn code_key(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// Shared memory required by replacement code on every host, keyed by the same
/// (length, FNV-1a) as CODE. The last field is the allocation in bytes.
const LDS_BYTES: &[(usize, u64, u32)] = include!("by_hash/lds_bytes.rs");

fn lds_rule(len: usize, fnv: u64) -> Option<u32> {
    LDS_BYTES.iter().find(|e| e.0 == len && e.1 == fnv).map(|e| e.2)
}

/// Only hash candidates. This runs once per lowering attempt, on the original code.
pub(super) fn lds_bytes(code: &[u8], cs: &crate::native::ComputeIo) -> u32 {
    if !LDS_BYTES.iter().any(|e| e.0 == code.len()) {
        return cs.lds_bytes();
    }
    lds_rule(code.len(), code_key(code)).unwrap_or_else(|| cs.lds_bytes())
}

/// What is overridden for one program. The default overrides nothing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Rules {
    /// `ds_swizzle_b32` gives 0 for a source lane outside EXEC, as the ISA has it (the
    /// instruction reads `thread_valid[j] ? data[j] : 0`), where every lane of the wave walks
    /// the code and EXEC is each lane's guard. Without the rule a swizzle reads whatever the
    /// source lane's register holds.
    pub swizzle_exec: bool,
    /// Registers whose values coming into a join over one of its edges the console never
    /// reads ([`Unread`]): the lowering takes those edges for dead (`Lower::live_edges`), so a
    /// value without a host form there stops nothing. The entry's comment says why no lane
    /// that comes that way reads them.
    pub unread: &'static [Unread],
}

/// Registers no lane carries to a read over one edge into a join: the join's and the
/// predecessor's block, each by the offset of its first instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Unread {
    pub join: usize,
    pub from: usize,
    pub regs: &'static [Reg],
}

/// (code hash, the saved container and the program's name, what is overridden).
const TABLE: &[(u64, &str, Rules)] = include!("by_hash/rules.rs");

/// The key of the program in `c`: see the module notes. None without a `DXIL` part.
fn key(c: &Container) -> Option<u64> {
    let code = c.part(FourCC::DXIL)?.data;
    let hash = blake3::hash(code);
    let mut first = [0u8; 8];
    first.copy_from_slice(&hash.as_bytes()[..8]);
    Some(u64::from_be_bytes(first))
}

/// The rules of the program in `c`.
pub(super) fn rules(c: &Container) -> Rules {
    let Some(key) = key(c) else {
        return Rules::default();
    };
    let Some(row) = TABLE.iter().find(|row| row.0 == key) else {
        return Rules::default();
    };
    row.2
}

thread_local! {
    /// The rules of the program being emitted on this thread ([`enter`]).
    static CURRENT: std::cell::Cell<Rules> =
        const { std::cell::Cell::new(Rules { swizzle_exec: false, unread: &[] }) };
}

/// Restores the rules that held before [`enter`] when dropped.
pub(super) struct Entered(Rules);

impl Drop for Entered {
    fn drop(&mut self) {
        CURRENT.set(self.0);
    }
}

/// Makes `rules` the current ones on this thread until the result is dropped: the lowering
/// reads them ([`current`]) for every form of the program it tries.
pub(super) fn enter(rules: Rules) -> Entered {
    Entered(CURRENT.replace(rules))
}

/// The rules of the program being emitted on this thread; none outside [`enter`].
pub(super) fn current() -> Rules {
    CURRENT.get()
}

thread_local! {
    /// The hash of the program being emitted on this thread ([`enter_hash`]).
    static HASH: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// Restores the hash that held before [`enter_hash`] when dropped.
pub(super) struct EnteredHash(u64);

impl Drop for EnteredHash {
    fn drop(&mut self) {
        HASH.set(self.0);
    }
}

/// Makes `hash` ([`hash`]) the current program's on this thread until the result is dropped.
pub(super) fn enter_hash(hash: u64) -> EnteredHash {
    EnteredHash(HASH.replace(hash))
}

/// The hash of the program being emitted on this thread; 0 outside [`enter_hash`].
pub(super) fn current_hash() -> u64 {
    HASH.get()
}

/// What is done differently for a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rule {
    /// A console wave64 compute program whose thread group is one console wave, on a host of
    /// 32-lane waves: the program as it is, with the per-lane branches around its cross-lane
    /// code taken by the whole console wave (`widen` in the parent module) and the two host
    /// waves exchanging through group memory – before the forms that leave skips out and
    /// before any approximate form. For a program whose wave is its unit of work (a tile, a probe):
    /// each half-wave on its own would compute half-tile results.
    WaveWide,
    /// A console wave64 compute program on a host of 32-lane waves: before any other form
    /// for such a host, the program as the console runs it with every thread carrying two
    /// console lanes (`lane_pairs` in the parent module). A host wave then is a whole console
    /// wave and gives the wave-wide values itself. A group of one wave can keep its own
    /// group memory and barriers. Larger groups use only the dword and initial barrier
    /// the host waves count themselves with. The entry's comment names the wave-wide
    /// values and why each half-wave's own would be wrong.
    LanePairs,
    /// A console wave64 compute program whose thread group is one console wave, on a host of
    /// 32-lane waves: before any approximate form, the program as the console runs it. The
    /// per-lane branches around its wave-wide values are taken by the whole console wave
    /// (`widen` in the parent module, on the program with every skip left in), and the two
    /// host waves exchange those values through group memory. The entry's comment names the
    /// wave-wide values and why each half-wave's own would be wrong.
    ///
    /// Unlike [`Rule::WaveWide`] it is tried after the exact forms, with the resources
    /// (waterfall proofs) tracked on the per-lane form of the program and with the lowering's
    /// rules for console branches (`lower::with_console_branches`: lane loops kept whole in
    /// their regions, values made of scalars read without an exchange).
    ConsoleBranches,
    /// A console wave64 compute program whose thread group is one console wave, on a host of
    /// 32-lane waves: the program as it is, with the per-lane branches around its cross-lane
    /// code taken by the whole console wave (`widen` in the parent module) and the two host
    /// waves exchanging through group memory – before the forms that leave skips out and
    /// before any approximate form – and its first-lane reads of values made of scalars alone
    /// given as what each thread's scalars make (`lower::with_made`, `made`), with no
    /// exchange. For a program whose wave is its unit of work: each half-wave on its own would
    /// compute half-wave results.
    ///
    /// Not `emit`'s own wave-wide form, which starts from the program with its skips left
    /// out: there a wave with no lane in EXEC walks into loops the console never enters with
    /// EXEC empty, and a loop left by a VCC test (`s_cbranch_vccz` back while no lane's compare
    /// holds) never ends, since no lane's compare can hold. It runs to the iteration limit
    /// with every group barrier inside it, which is what stood on the card in four runs
    /// (`ptfx_CS_lightAtlas_Sprite`, 0x3898..0x612c, entered with the skip at 0x377c gone).
    WaveWideMade,
    /// A console wave64 compute program on a host of 32-lane waves whose only wave-wide values
    /// are the allocation idiom's (`lower::wave_local` proves it, or the rule does nothing):
    /// before any other form, each host wave as a wave of its own (`lower::with_local_waves`).
    /// Each host wave counts its own lanes and reserves its own slots with its own atomic add:
    /// no group barrier and no group memory but the dword the host waves count themselves with.
    /// For a program whose first form translates, with the two host waves exchanging lane masks
    /// and the reservation's base through group memory, and loses one host wave's slots on a
    /// host: the entry's comment says what was seen.
    LocalWaves,
}

const WHOLE: &[(u64, Rule)] = include!("by_hash/whole.rs");

/// Optimization profile selected for a single program by hash (`PROFILES` or
/// `LARP_SHADER_PROFILES`), trading cross-block CSE, hoisting, and
/// rematerialization against Wave32 register pressure and occupancy.
/// Adapted from @frizzynero (nerofrizzy/Whiskey v0.1.1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) enum OptProfile {
    /// Default pressure-aware heuristic (`Balanced` / `WideLoads` / `Standard`).
    #[default]
    Auto,
    /// Pure baseline: full cross-block CSE, `DOM_LOADS`, descriptor hoisting, LICM.
    Standard,
    /// Pressure-aware relief: local handles/host-table/fixed/const-int,
    /// no `DOM_LOADS`, no heap-handle hoisting, capped header LICM & loop handles.
    Balanced,
    /// Full pressure relief: all CSE block-local, no `DOM_LOADS`,
    /// no `place_descriptors`, no heap-handle hoisting, no LICM.
    Aggressive,
    /// Baseline minus `place_descriptors`, `hoist_heap_handles`, and cross-block
    /// `FIXED`/`DOM_LOADS`; keeps full cross-block pure `REUSE` and LICM.
    NoFixed,
    /// Baseline minus `place_descriptors`, `hoist_heap_handles`, and LICM;
    /// keeps full cross-block pure `REUSE` and `FIXED`/`DOM_LOADS`.
    NoHoist,
    /// Baseline + Phase 1 cross-block sinking + Phase 2 selective rematerialization.
    RematOnly,
    /// `Balanced` + Phase 1 cross-block sinking + Phase 2 selective rematerialization.
    BalancedRemat,
    /// `Balanced` + Phase 1 + Phase 2 + Phase 3 intra-block sinking.
    BalancedSinkRemat,
    /// `Aggressive` + Phase 1 cross-block sinking + Phase 2 selective rematerialization.
    AggressiveRemat,
    /// `Aggressive` + Phase 1 + Phase 2 + Phase 3 intra-block sinking.
    AggressiveSinkRemat,
    /// `NoHoist` + Phase 1 cross-block sinking + Phase 2 selective rematerialization.
    NoHoistRemat,
    /// `NoFixed` + Phase 1 cross-block sinking + Phase 2 selective rematerialization.
    NoFixedRemat,
    /// `Standard` + aggressive shifted & reassociated 128-bit `Load4` raw-buffer vectorization.
    WideLoads,
    /// `Balanced` + `wide_shifted_loads`.
    BalancedWide,
    /// `BalancedRemat` + `wide_shifted_loads`.
    BalancedRematWide,
    /// `BalancedSinkRemat` + `wide_shifted_loads`.
    BalancedSinkRematWide,
    /// `NoHoist` + `wide_shifted_loads`.
    NoHoistWide,
    /// `AggressiveSinkRemat` + `wide_shifted_loads`.
    AggressiveSinkRematWide,
    /// `Standard` CSE/LICM/dom_loads, but `place_descriptors` hoists only loop descriptors.
    LoopOnlyDesc,
    /// `LoopOnlyDesc` + `wide_shifted_loads`.
    LoopOnlyDescWide,
}

impl OptProfile {
    fn tag(self) -> u64 {
        match self {
            Self::Auto => 0,
            Self::Standard => 1,
            Self::Balanced => 2,
            Self::Aggressive => 3,
            Self::NoFixed => 4,
            Self::NoHoist => 5,
            Self::RematOnly => 6,
            Self::BalancedRemat => 7,
            Self::BalancedSinkRemat => 8,
            Self::AggressiveRemat => 9,
            Self::AggressiveSinkRemat => 10,
            Self::NoHoistRemat => 11,
            Self::NoFixedRemat => 12,
            Self::WideLoads => 13,
            Self::BalancedWide => 14,
            Self::BalancedRematWide => 15,
            Self::BalancedSinkRematWide => 16,
            Self::NoHoistWide => 17,
            Self::AggressiveSinkRematWide => 18,
            Self::LoopOnlyDesc => 19,
            Self::LoopOnlyDescWide => 20,
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "auto" | "default" => Some(Self::Auto),
            "standard" | "std" | "baseline" => Some(Self::Standard),
            "balanced" | "bal" | "exp9b" => Some(Self::Balanced),
            "aggressive" | "agg" | "exp9" => Some(Self::Aggressive),
            "nofixed" | "no_fixed" => Some(Self::NoFixed),
            "nohoist" | "no_hoist" => Some(Self::NoHoist),
            "rematonly" | "remat_only" | "remat" => Some(Self::RematOnly),
            "balancedremat" | "balanced_remat" | "balremat" => Some(Self::BalancedRemat),
            "balancedsinkremat" | "balanced_sink_remat" | "balsink" | "exp10" => {
                Some(Self::BalancedSinkRemat)
            }
            "aggressiveremat" | "aggressive_remat" | "aggremat" => Some(Self::AggressiveRemat),
            "aggressivesinkremat" | "aggressive_sink_remat" | "aggsink" => {
                Some(Self::AggressiveSinkRemat)
            }
            "nohoistremat" | "nohoist_remat" | "no_hoist_remat" => Some(Self::NoHoistRemat),
            "nofixedremat" | "nofixed_remat" | "no_fixed_remat" => Some(Self::NoFixedRemat),
            "wideloads" | "wide_loads" | "load4" => Some(Self::WideLoads),
            "balancedwide" | "balanced_wide" => Some(Self::BalancedWide),
            "balancedrematwide" | "balanced_remat_wide" => Some(Self::BalancedRematWide),
            "balancedsinkrematwide" | "balanced_sink_remat_wide" => {
                Some(Self::BalancedSinkRematWide)
            }
            "nohoistwide" | "no_hoist_wide" => Some(Self::NoHoistWide),
            "aggressivesinkrematwide" | "aggressive_sink_remat_wide" => {
                Some(Self::AggressiveSinkRematWide)
            }
            "looponlydesc" | "loop_only_desc" => Some(Self::LoopOnlyDesc),
            "looponlydescwide" | "loop_only_desc_wide" => Some(Self::LoopOnlyDescWide),
            _ => None,
        }
    }
}

const PROFILES: &[(u64, OptProfile)] = include!("by_hash/profiles.rs");

struct EnvProfiles {
    map: std::collections::HashMap<u64, OptProfile>,
    wildcard: Option<OptProfile>,
}

fn parse_profile_spec(spec: &str) -> EnvProfiles {
    let mut map = std::collections::HashMap::new();
    let mut wildcard = None;
    for raw_line in spec.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        for token in line.split([',', ';']) {
            let token = token.trim();
            if token.is_empty() {
                continue;
            }
            let Some((lhs, rhs)) = token.split_once('=') else {
                continue;
            };
            let Some(prof) = OptProfile::parse(rhs) else {
                continue;
            };
            let key = lhs.trim();
            if key == "*" {
                wildcard = Some(prof);
            } else {
                let hex = key
                    .strip_prefix("0x")
                    .or_else(|| key.strip_prefix("0X"))
                    .unwrap_or(key);
                if let Ok(h) = u64::from_str_radix(hex, 16) {
                    map.insert(h, prof);
                }
            }
        }
    }
    EnvProfiles { map, wildcard }
}

fn env_profiles() -> &'static EnvProfiles {
    static ENV: std::sync::OnceLock<EnvProfiles> = std::sync::OnceLock::new();
    ENV.get_or_init(|| {
        let Some(val) = std::env::var("LARP_SHADER_PROFILES").ok() else {
            return EnvProfiles {
                map: std::collections::HashMap::new(),
                wildcard: None,
            };
        };
        let trimmed = val.trim();
        let text = if let Some(path) = trimmed.strip_prefix('@') {
            std::fs::read_to_string(path).unwrap_or_default()
        } else {
            trimmed.to_owned()
        };
        parse_profile_spec(&text)
    })
}

/// The resolved optimization profile for program hash `h`.
/// Returns `OptProfile::Auto` for `h == 0` (synthetic modules outside `enter_hash`).
pub(crate) fn opt_profile_of(h: u64) -> OptProfile {
    if h == 0 {
        return OptProfile::Auto;
    }
    let env = env_profiles();
    if let Some(&prof) = env.map.get(&h) {
        return prof;
    }
    if let Some(prof) = env.wildcard {
        return prof;
    }
    PROFILES
        .iter()
        .find(|e| e.0 == h)
        .map_or(OptProfile::Auto, |e| e.1)
}

/// The resolved optimization profile of the program currently being emitted on this thread.
pub(crate) fn current_opt_profile() -> OptProfile {
    opt_profile_of(current_hash())
}

/// Programs whose LDS reads stay inside the group's memory in the lanes outside EXEC
/// (`lower::with_idle_lds_reads`). Each of them runs on a host of 32-lane waves in a form that
/// leaves skips or early-outs out, so that every lane walks to the group barriers its LDS
/// accesses need; the lanes the console keeps out of a region then stand at its `ds_read`s
/// with whatever their address registers last held (the places of each program with its
/// entries).
// The same holds for every program that reads LDS under a guard; the rule is by hash only so
// that the other programs' translations stay as they are.
const IDLE_LDS_READS: &[u64] = include!("by_hash/idle_lds_reads.rs");

/// Whether the program in `c` is one of [`IDLE_LDS_READS`].
pub(super) fn idle_lds_reads(c: &Container) -> bool {
    idle_lds_reads_of(hash(c))
}

fn idle_lds_reads_of(h: u64) -> bool {
    IDLE_LDS_READS.contains(&h)
}

/// Programs that are one console wave per group and keep wave-uniform data in VGPRs: the
/// lowering asks [`super::alike`] what every lane of the console wave holds alike and which
/// blocks the wave reaches together, instead of the plainer `lower::lane_uniform` and
/// `lower::all_lane_blocks`. A first-lane read of a value alike in every lane is then the
/// lane's own value (no exchange), and a branch on such values is one the wave takes
/// together (the two host waves can meet behind it).
const ALIKE: &[u64] = include!("by_hash/alike.rs");

/// Programs whose LDS is read and written in one lane-branch region that only lanes of one
/// half of the console wave enter (`lower::lds_meetings` with the lane's number): one host wave
/// holds all of them, and the halves meet before and after the region.
const HALF_WAVE_LDS: &[u64] = include!("by_hash/half_wave_lds.rs");

/// Programs whose lane reads (`v_readlane_b32` at a lane of the other host wave, in a block
/// every lane runs) that stand together in one block share their two group barriers, one LDS
/// dword each (`Lower::lane_reads`).
const BATCHED_LANE_READS: &[u64] = include!("by_hash/batched_lane_reads.rs");

/// Programs that load a 4-dword buffer view from their table only to read its record count
/// (dword 2) as a number, and use the view for nothing else (`Lower::descriptor_data`): the
/// count is the host view's size over the stride of the program's used-resource entry, as for
/// a view an instruction uses.
const COUNTED_VIEWS: &[u64] = include!("by_hash/counted_views.rs");

/// Programs whose immediate sampler is one of two constants by the branch the wave took
/// (`Lower::chosen_samplers`): each constant gets a static sampler of its own, the sample is made
/// with each at the same place and coordinates, and each channel is taken from the sample of the
/// edge the wave came into the join by. The host has no sampler handle that control flow picks
/// (neither a phi nor a select of handles), so the program does not translate otherwise. What
/// the console code does, and the places of each program: with the entries.
const CHOSEN_SAMPLERS: &[u64] = include!("by_hash/chosen_samplers.rs");

/// Programs of several console waves per group, on a host of 32-lane waves, whose LDS needs no
/// barrier beyond the console's own when each host wave runs as a wave of its own (local waves,
/// `lower::with_local_waves`): between two of the console's `s_barrier`s, every LDS dword that
/// one lane writes and another lane reads is touched only by atomics, or by one lane alone. The
/// two host waves of a console wave then keep every order the program relies on without the
/// group barriers a console wave split in two otherwise gets before its LDS accesses
/// (`lower::lds_meetings`), and the wave-wide values are the allocation idiom's, whose
/// reservation may be an atomic add on a counter in LDS (`lower::wave_local`), shared by the
/// whole group as a buffer counter is by every group. These programs' local waves reserve no
/// exchange dwords. (The host waves' own count, `wave_base`, keeps its barrier in the prologue.)
///
/// The number is the LDS the program's own arrays take, in dwords (the console allocates in
/// 512-byte steps): the dword the host waves count themselves with (`wave_base`) goes after it,
/// inside the 32 KiB a host group may have. Every form of the program gets its LDS cut to that
/// number, so the program must not reach past it: say in the entry what bounds its addresses.
const OWN_BARRIERS: &[(u64, u32)] = include!("by_hash/own_barriers.rs");

/// Pixel programs whose unordered views are all rasterizer ordered on the console (its
/// primitive-ordered section, which waits for the earlier overlapping waves before it reads
/// and writes them): every UAV handle of the program is declared rasterizer ordered
/// (`Shader::heap_handle`). What in the console code shows which views the section orders:
/// with the entries.
const ORDERED_VIEWS: &[u64] = include!("by_hash/ordered_views.rs");

/// Compute programs whose LDS atomic adds (`ds_add_u32`, `ds_add_rtn_u32`) are emitted as a
/// compare-exchange loop on the dword (`lower::Lower::lds_exchanged_add`) instead of an
/// `atomicrmw add`: the same value stored, the same old value returned, for a host driver that
/// refuses the pipeline of the program with the atomic add. What the program adds and what
/// the driver refuses: with the entries.
const EXCHANGED_ADDS: &[u64] = include!("by_hash/exchanged_adds.rs");

/// Programs whose scalar buffer reads (`s_buffer_load_dword*`) of a table's SRV at an offset
/// the code computes must stop at the title's view (`Lower::smem`): each such entry is taken
/// as a slot alone (`HostShader::slot_views`), so the host binds a raw view with the title's
/// bounds and D3D12 gives zero past it, as the console's range check does. Elsewhere the
/// entry may be served from the whole-heap view (`BYTES_IN_HEAP`), which keeps the view's
/// start but not its end. What the program reads past its view: with the entries.
const BOUNDED_SCALAR_READS: &[u64] = include!("by_hash/bounded_scalar_reads.rs");

/// The lowering details switched on for one program. The default switches nothing on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Lowering {
    /// [`ALIKE`].
    pub alike: bool,
    /// [`HALF_WAVE_LDS`].
    pub halves: bool,
    /// [`BATCHED_LANE_READS`].
    pub batch: bool,
    /// [`COUNTED_VIEWS`].
    pub counted: bool,
    /// [`CHOSEN_SAMPLERS`].
    pub chosen_samplers: bool,
    /// [`OWN_BARRIERS`]: the dwords of LDS the program's own arrays take.
    pub own_barriers: Option<u32>,
    /// [`ORDERED_VIEWS`].
    pub ordered_views: bool,
    /// [`EXCHANGED_ADDS`].
    pub exchanged_adds: bool,
    /// [`BOUNDED_SCALAR_READS`].
    pub bounded_scalar_reads: bool,
    /// Table view containing a scalar unsigned UAV: user-data index and table dword.
    pub uint_buffer: Option<(u8, u32)>,
}

/// The lowering details of the program in `c`.
pub(super) fn lowering(c: &Container) -> Lowering {
    lowering_of(hash(c))
}

fn lowering_of(h: u64) -> Lowering {
    Lowering {
        alike: ALIKE.contains(&h),
        halves: HALF_WAVE_LDS.contains(&h),
        batch: BATCHED_LANE_READS.contains(&h),
        counted: COUNTED_VIEWS.contains(&h),
        chosen_samplers: CHOSEN_SAMPLERS.contains(&h),
        own_barriers: OWN_BARRIERS.iter().find(|e| e.0 == h).map(|e| e.1),
        ordered_views: ORDERED_VIEWS.contains(&h),
        exchanged_adds: EXCHANGED_ADDS.contains(&h),
        bounded_scalar_reads: BOUNDED_SCALAR_READS.contains(&h),
        uint_buffer: classifier_flags(h, classifier_uint()),
    }
}

/// Whether the classifiers use R32_UINT for packed tile flags. Adapted from
/// VGLALALA/vodka-rdna 6b35050 and iceboerg00/larp-amd 526e909. This loses
/// tiled shadows on RTX 5060, so only AMD uses it by default.
pub fn classifier_uint() -> bool {
    static ASKED: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    let asked = ASKED.get_or_init(|| {
        super::lighting_override(std::env::var("LARP_CLASSIFIER_UINT").ok().as_deref())
    });
    asked.unwrap_or_else(super::host_is_amd)
}

fn classifier_flags(hash: u64, enabled: bool) -> Option<(u8, u32)> {
    (enabled && matches!(hash, 0x9991e29feaa26e3e | 0x67353810417f6c19 | 0x4e9b58cc637d9272))
        .then_some((4, 480))
}

#[test]
fn amd_lighting_only_types_the_three_classifier_flag_buffers() {
    for amd in [false, true] {
        for (value, enabled) in [
            (None, amd),
            (Some("invalid"), amd),
            (Some("0"), false),
            (Some(" off "), false),
            (Some("FALSE"), false),
            (Some("1"), true),
            (Some(" On "), true),
        ] {
            let uint = super::lighting_override(value).unwrap_or(amd);
            for hash in [0x9991e29feaa26e3e, 0x67353810417f6c19, 0x4e9b58cc637d9272] {
                assert_eq!(classifier_flags(hash, uint), enabled.then_some((4, 480)));
            }
            assert_eq!(classifier_flags(0x9991e29feaa26e3f, uint), None);
        }
    }
}

thread_local! {
    /// The lowering details of the program being emitted on this thread ([`enter_lowering`]).
    static LOWERING: std::cell::Cell<Lowering> =
        const { std::cell::Cell::new(Lowering {
            alike: false,
            halves: false,
            batch: false,
            counted: false,
            chosen_samplers: false,
            own_barriers: None,
            ordered_views: false,
            exchanged_adds: false,
            bounded_scalar_reads: false,
            uint_buffer: None,
        }) };
}

/// Restores the details that held before [`enter_lowering`] when dropped.
pub(super) struct EnteredLowering(Lowering);

impl Drop for EnteredLowering {
    fn drop(&mut self) {
        LOWERING.set(self.0);
    }
}

/// Makes `l` the current details on this thread until the result is dropped: the lowering
/// reads them ([`current_lowering`]) for every form of the program it tries.
pub(super) fn enter_lowering(l: Lowering) -> EnteredLowering {
    EnteredLowering(LOWERING.replace(l))
}

/// The lowering details of the program being emitted on this thread; none outside
/// [`enter_lowering`].
pub(super) fn current_lowering() -> Lowering {
    LOWERING.get()
}

/// Programs whose stripped forms (`ir::without_early_outs`, `ir::without_skips`, alone or under
/// the wave-wide branches) keep each `s_cbranch_execz` they leave out as a mark, and keep a wave
/// that has no lane left there from what the console does not run behind it (`ir::gone_on`,
/// `lower::Lower::gone`): at an early-out it ends; behind a skip it loads and stores nothing and
/// leaves every loop at its next test. What in the console code asks for it: with the entries.
///
/// Keyed by hash so that no other program reaches the code: CS_ClusterLightsWorldSpace
/// (d3e5b737ea7cc150), whose APPROXIMATE local-waves form also leaves early-outs out, chose
/// another form with it and stays as it was.
pub(super) const STRIPPED_GONE: &[u64] = include!("by_hash/stripped_gone.rs");

/// Programs of [`STRIPPED_GONE`] whose stripped forms also leave out the cautious half of the
/// stall guard (`ir::loops_open`): the tiled shadow programs, which keep skips to it and fall
/// to the approximate local-waves form with them (5 each in the first three). Their marks already end every loop
/// of a region for a wave with no lane left. Keyed by hash so that the water program the guard
/// was written for (CS_TransmissionVolumetrics_Tiled, dark 8 x 8 slabs without it) keeps it.
pub(super) const LOOPS_OPEN: &[u64] = &[
    0xd7db57731ada919b, // CS_ShadowRenderTiledCascadesAlphaPPPC
    0xb4b0427232707598, // CS_ShadowRenderTiledMiscHairPPPC
    0xabd7a22106898c66, // CS_ShadowRenderTiledMiscHairAlphaPPPC
    0xf133e35efed2a48a, // CS_ShadowRenderTiledCascadesAlphaCBPPPC
    0x20b78ee12ecdb57d, // CS_ShadowRenderTiledCascadesCBPPPC
    0xce79e9eba7ae0348, // CS_ShadowRenderTiledCascadesPPPC
    0xfa0bd10a35bfef3c, // CS_ShadowRenderTiledMiscAlphaPPPC
    0x922e1d0ee1e19a85, // CS_ShadowRenderTiledCascadesAlphaCB
    0xbe6ce5d849d51127, // CS_ShadowRenderTiledCascadesCB
];

/// Whether the program in `c` is one of [`LOOPS_OPEN`].
pub(super) fn loops_open(c: &Container) -> bool {
    LOOPS_OPEN.contains(&hash(c))
}

/// Whether the program in `c` is one of [`STRIPPED_GONE`].
pub(super) fn stripped_gone(c: &Container) -> bool {
    stripped_gone_of(hash(c))
}

fn stripped_gone_of(h: u64) -> bool {
    STRIPPED_GONE.contains(&h)
}

/// The hash `c` is known by, as a number (its 16 hex digits).
pub(super) fn hash(c: &Container) -> u64 {
    let h = blake3::hash(c.raw);
    u64::from_be_bytes(h.as_bytes()[..8].try_into().expect("8 bytes"))
}

/// The rule for the program in `c`, if it has one.
pub(super) fn rule(c: &Container) -> Option<Rule> {
    rule_of(hash(c))
}

fn rule_of(h: u64) -> Option<Rule> {
    if matches!(h, 0x922e1d0ee1e19a85 | 0xbe6ce5d849d51127 | 0x2620_6188_6907_2a85)
        && !crate::paired_shadows()
    {
        return (h == 0x2620_6188_6907_2a85).then_some(Rule::WaveWide);
    }
    WHOLE.iter().find(|e| e.0 == h).map(|e| e.1)
}

// CS_TemporalResolve2_Water. Adapted from TibixDev, iceboerg00/larp-amd #720
// (d13781ef). The two five-tap fallback searches omit the depth-guided
// taps' ray-ID check. These are byte offsets in this exact program.
const WATER_RESOLVE: u64 = 0x9a33_a94e_2820_9a2f;
const WATER_FALLBACK_LOADS: &[usize] = &[
    0x12244, 0x12294, 0x122d0, 0x12314, 0x1236c,
    0x1246c, 0x124bc, 0x124f8, 0x1253c, 0x12594,
];
// (root table slot, dword in the table), as returned by Lower::table_place.
const WATER_RADIANCE: (u8, u32) = (1, 13 * 8);
const WATER_RAY_ID: (u8, u32) = (1, 6 * 8);
// The center and all 85 guided neighbors mask bit 29 before accepting
// radiance (first v_and_b32 at 0x5f8). The no-ray sentinel also sets it.
pub(super) const WATER_REJECT_BIT: u32 = 1 << 29;

pub(super) fn water_ray_load(hash: u64, place: Option<(u8, u32)>) -> bool {
    hash == WATER_RESOLVE && place == Some(WATER_RAY_ID)
}

pub(super) fn water_fallback_load(hash: u64, offset: usize) -> bool {
    hash == WATER_RESOLVE && WATER_FALLBACK_LOADS.contains(&offset)
}

/// Reuse the ray ID only if the same table already supplies its texture SRV.
pub(super) fn water_ray_view(
    radiance: Option<(u8, u32)>,
    user_data: u8,
    used: &[crate::UsedResource],
) -> Option<(u8, u32)> {
    (radiance == Some(WATER_RADIANCE)
        && used.iter().any(|u| {
            u.root == crate::RootType::Table
                && u.kind == crate::ResourceType::Srv
                && u.user_data == user_data
                && (u.slot, u.table_offset_dwords) == WATER_RAY_ID
                && u.dwords == 8
        }))
    .then_some(WATER_RAY_ID)
}

fn feed_water_fallback(f: &mut Feed, hash: u64) -> bool {
    if hash != WATER_RESOLVE {
        return false;
    }
    f.u64(11);
    f.u32(WATER_REJECT_BIT);
    for (slot, dword) in [WATER_RADIANCE, WATER_RAY_ID] {
        f.u8(slot);
        f.u32(dword);
    }
    f.list(WATER_FALLBACK_LOADS, |f, &offset| f.usize(offset));
    true
}

/// [`rules_for`] of a program no table names.
pub const NO_RULES: [u8; 32] = [0; 32];

/// The rules by hash that apply to the program in `container`, as one digest of their values
/// (not of their source text, so that a comment or the order of a table's entries changes
/// nothing): what each lookup above gives for it, the same lookups [`super::translate`]
/// consults, and the [`super::sites`] entry ([`super::sites::feed`]), each in a canonical
/// encoding behind a tag of its own; [`NO_RULES`] when none applies. The shader cache keys
/// each translation on it (`larp-gpu` `shader_cache`), and the tables' data files
/// (`by_hash/`, `sites/`) are not among the translator's sources ([`crate::sources`]): an
/// entry edited, added or removed changes the key of the programs it applies to and of no
/// other. What an entry's fields mean is this file's and the lowering's code, which are.
pub fn rules_for(container: &[u8]) -> [u8; 32] {
    let Ok(c) = Container::parse(container) else {
        return NO_RULES;
    };
    let h = hash(&c);
    let mut f = Feed(blake3::Hasher::new());
    // Hash the stored code once for both the replacements and their LDS allocation.
    let mut any = super::translated_program(&c)
        .is_ok_and(|p| feed_code(&mut f, p.code.len(), code_key(&p.code)));
    // [`TABLE`], by the code's key
    let r = rules(&c);
    if r != Rules::default() {
        let Rules { swizzle_exec, unread } = r;
        f.u64(2);
        f.bool(swizzle_exec);
        f.list(unread, |f, u| {
            let Unread { join, from, regs } = u;
            f.usize(*join);
            f.usize(*from);
            f.list(regs, |f, &r| f.reg(r));
        });
        any = true;
    }
    // [`WHOLE`]
    if let Some(rule) = rule_of(h) {
        f.u64(3);
        f.u64(match rule {
            Rule::WaveWide => 0,
            Rule::LanePairs => 1,
            Rule::ConsoleBranches => 2,
            Rule::WaveWideMade => 3,
            Rule::LocalWaves => 4,
        });
        any = true;
    }
    // the lowering lists
    let l = lowering_of(h);
    if l != Lowering::default() {
        let Lowering {
            alike, halves, batch, counted, chosen_samplers, own_barriers, ordered_views, exchanged_adds,
            bounded_scalar_reads, uint_buffer,
        } = l;
        f.u64(4);
        for on in [alike, halves, batch, counted, chosen_samplers] {
            f.bool(on);
        }
        match own_barriers {
            None => f.u64(0),
            Some(dwords) => {
                f.u64(1);
                f.u32(dwords);
            }
        }
        f.bool(ordered_views);
        f.bool(exchanged_adds);
        if let Some((user_data, dword)) = uint_buffer {
            f.u64(8);
            f.u64(u64::from(user_data));
            f.u32(dword);
        }
        // Only when on, so that the digest of every program the list does not name stays
        // as it was.
        if bounded_scalar_reads {
            f.u64(9);
        }
        any = true;
    }
    if idle_lds_reads_of(h) {
        f.u64(5);
        any = true;
    }
    if stripped_gone_of(h) {
        f.u64(6);
        any = true;
    }
    any |= feed_water_fallback(&mut f, h);
    // (tag 7)
    any |= super::sites::feed(h, &mut f);
    // (tag 12) per-shader optimization profile (`PROFILES` / `LARP_SHADER_PROFILES`)
    let prof = opt_profile_of(h);
    if prof != OptProfile::Auto {
        f.u64(12);
        f.u64(prof.tag());
        any = true;
    }
    if any { *f.0.finalize().as_bytes() } else { NO_RULES }
}

fn feed_code(f: &mut Feed, len: usize, fnv: u64) -> bool {
    let mut any = feed_replacements(f, code_rules_for(len, fnv));
    // [`LDS_BYTES`], by the same code
    if let Some(bytes) = lds_rule(len, fnv) {
        f.u64(10);
        f.u32(bytes);
        any = true;
    }
    any
}

fn feed_replacements(f: &mut Feed, rules: impl Iterator<Item = &'static Code>) -> bool {
    let mut any = false;
    for rule in rules {
        let Code { len, fnv, from, to, words, every_host } = rule;
        f.u64(1);
        f.usize(*len);
        f.u64(*fnv);
        f.usize(*from);
        f.usize(*to);
        f.list(words, |f, &w| f.u32(w));
        f.bool(*every_host);
        any = true;
    }
    any
}

/// The encoding [`rules_for`] digests: every number as 8 bytes little-endian, a list with its
/// length first, a choice by a number of its own.
pub(super) struct Feed(blake3::Hasher);

impl Feed {
    pub(super) fn u64(&mut self, v: u64) {
        self.0.update(&v.to_le_bytes());
    }

    pub(super) fn usize(&mut self, v: usize) {
        self.u64(v as u64);
    }

    pub(super) fn u32(&mut self, v: u32) {
        self.u64(u64::from(v));
    }

    pub(super) fn u8(&mut self, v: u8) {
        self.u64(u64::from(v));
    }

    pub(super) fn bool(&mut self, v: bool) {
        self.u64(u64::from(v));
    }

    pub(super) fn reg(&mut self, r: Reg) {
        match r {
            Reg::S(n) => {
                self.u64(0);
                self.u8(n);
            }
            Reg::Scc => self.u64(1),
            Reg::V(n) => {
                self.u64(2);
                self.u8(n);
            }
        }
    }

    pub(super) fn list<T>(&mut self, items: &[T], mut each: impl FnMut(&mut Self, &T)) {
        self.usize(items.len());
        for item in items {
            each(self, item);
        }
    }
}

#[cfg(test)]
mod reflection_tests;

#[cfg(test)]
mod sun_tile_tests;

#[cfg(test)]
mod water_fallback_tests {
    use super::*;
    use crate::{ResourceType, RootType, UsedResource};

    #[test]
    fn only_two_five_tap_searches_are_guarded_and_keyed() {
        let mut expected = Feed(blake3::Hasher::new());
        expected.u64(11);
        expected.u32(0x2000_0000);
        for dword in [104, 48] {
            expected.u8(1);
            expected.u32(dword);
        }
        expected.usize(10);
        for base in [0x12244, 0x1246c] {
            for delta in [0, 0x50, 0x8c, 0xd0, 0x128] {
                let offset = base + delta;
                assert!(water_fallback_load(0x9a33_a94e_2820_9a2f, offset));
                assert!(!water_fallback_load(WATER_RESOLVE ^ 1, offset));
                expected.usize(offset);
            }
        }
        assert!(!water_fallback_load(WATER_RESOLVE, 0x112bc)); // depth-guided tap
        assert!(!water_fallback_load(WATER_RESOLVE, 0x127b8)); // history input
        let mut actual = Feed(blake3::Hasher::new());
        assert!(!feed_water_fallback(&mut actual, WATER_RESOLVE ^ 1));
        assert!(feed_water_fallback(&mut actual, WATER_RESOLVE));
        assert_eq!(actual.0.finalize(), expected.0.finalize());
    }

    #[test]
    fn ray_id_requires_the_matching_table_and_texture_view() {
        let id = UsedResource {
            kind: ResourceType::Srv,
            root: RootType::Table,
            table_offset_dwords: 48,
            lower_bound: 6,
            stride: 0,
            dwords: 8,
            user_data: 4,
            slot: 1,
        };
        let color = Some((1, 104));
        assert!(water_ray_load(WATER_RESOLVE, Some((1, 48))));
        assert!(!water_ray_load(WATER_RESOLVE ^ 1, Some((1, 48))));
        for wrong in [None, Some((2, 48)), Some((1, 40)), color] {
            assert!(!water_ray_load(WATER_RESOLVE, wrong));
        }
        assert_eq!(water_ray_view(color, 4, &[id]), Some((1, 48)));
        for wrong in [None, Some((2, 104)), Some((1, 96))] {
            assert_eq!(water_ray_view(wrong, 4, &[id]), None);
        }
        assert_eq!(water_ray_view(color, 4, &[]), None);
        for wrong in [
            UsedResource { slot: 2, ..id },
            UsedResource { user_data: 5, ..id },
            UsedResource { table_offset_dwords: 56, ..id },
            UsedResource { root: RootType::Descriptor, ..id },
            UsedResource { kind: ResourceType::Uav, ..id },
            UsedResource { dwords: 4, ..id },
        ] {
            assert_eq!(water_ray_view(color, 4, &[wrong]), None);
        }
    }
}

#[cfg(test)]
mod loops_open_tests {
    use super::*;

    /// The nine tiled shadow programs that leave the cautious stall guard out.
    const SHADOWS: [u64; 9] = [
        0xd7db57731ada919b,
        0xb4b0427232707598,
        0xabd7a22106898c66,
        0xf133e35efed2a48a,
        0x20b78ee12ecdb57d,
        0xce79e9eba7ae0348,
        0xfa0bd10a35bfef3c,
        0x922e1d0ee1e19a85,
        0xbe6ce5d849d51127,
    ];

    /// CS_TV_Tiled, the water program the cautious guard was written for.
    const WATER: u64 = 0x5dc3b25986622949;

    #[test]
    fn the_table_holds_the_nine_shadow_programs_and_nothing_else() {
        let mut table = LOOPS_OPEN.to_vec();
        table.sort_unstable();
        let mut shadows = SHADOWS.to_vec();
        shadows.sort_unstable();
        assert_eq!(table, shadows);
    }

    #[test]
    fn every_shadow_program_is_also_stripped_gone() {
        // The table only narrows STRIPPED_GONE: a program outside it never reaches the guard.
        for h in SHADOWS {
            assert!(stripped_gone_of(h), "{h:#018x}");
        }
    }

    #[test]
    fn the_water_program_keeps_the_cautious_guard() {
        // It is stripped like the shadows, so only this table keeps the guard on for it.
        assert!(stripped_gone_of(WATER));
        assert!(!LOOPS_OPEN.contains(&WATER));
    }

    #[test]
    fn tables_name_each_program_once() {
        let tables: [(&str, Vec<u64>); 15] = [
            ("TABLE", TABLE.iter().map(|e| e.0).collect()),
            ("WHOLE", WHOLE.iter().map(|e| e.0).collect()),
            ("PROFILES", PROFILES.iter().map(|e| e.0).collect()),
            ("OWN_BARRIERS", OWN_BARRIERS.iter().map(|e| e.0).collect()),
            ("IDLE_LDS_READS", IDLE_LDS_READS.to_vec()),
            ("ALIKE", ALIKE.to_vec()),
            ("HALF_WAVE_LDS", HALF_WAVE_LDS.to_vec()),
            ("BATCHED_LANE_READS", BATCHED_LANE_READS.to_vec()),
            ("COUNTED_VIEWS", COUNTED_VIEWS.to_vec()),
            ("CHOSEN_SAMPLERS", CHOSEN_SAMPLERS.to_vec()),
            ("ORDERED_VIEWS", ORDERED_VIEWS.to_vec()),
            ("EXCHANGED_ADDS", EXCHANGED_ADDS.to_vec()),
            ("BOUNDED_SCALAR_READS", BOUNDED_SCALAR_READS.to_vec()),
            ("STRIPPED_GONE", STRIPPED_GONE.to_vec()),
            ("LOOPS_OPEN", LOOPS_OPEN.to_vec()),
        ];
        for (name, table) in tables {
            let mut seen = std::collections::HashSet::new();
            let twice: Vec<String> = table
                .iter()
                .filter(|&&h| !seen.insert(h))
                .map(|h| format!("{h:016x}"))
                .collect();
            assert!(twice.is_empty(), "{name} names {twice:?} more than once");
        }
    }

    /// The decoration blur's two programs, and no other, read their table's SRV with bounds.
    #[test]
    fn bounded_scalar_reads_name_the_decoration_blur_only() {
        for h in [0xfd67_a8f1_ed9d_bd52, 0x99c7_7b68_6a2d_332c] {
            let on = Lowering { bounded_scalar_reads: true, ..Lowering::default() };
            assert_eq!(lowering_of(h), on, "{h:016x}");
        }
        assert!(!lowering_of(0xfd67_a8f1_ed9d_bd53).bounded_scalar_reads);
        assert_eq!(BOUNDED_SCALAR_READS.len(), 2);
    }
}

#[cfg(test)]
mod tiled_shadow_tests {
    use super::stripped_gone_of;

    #[test]
    fn tiled_shadows_keep_distinct_routes_and_guarded_fallbacks() {
        let paired = [
            0xab5455fc6abb804f, 0x31d703207b51549a, 0x1d44a723bdebbf27,
            0x65de113e23fa4fdd, 0x466ec41d3f9d24c0, 0x56f3bf2d9388e5a7,
            0x240cb516c1af0bc3, 0xb4b0427232707598, 0xabd7a22106898c66,
            0xd7db57731ada919b, 0x804b342cb4b9d1e9, // existing MiscCB route
            0x922e1d0ee1e19a85, 0xbe6ce5d849d51127, // two #432 routes, paired by default
        ];
        for h in paired {
            assert_eq!(super::rule_of(h), Some(super::Rule::LanePairs), "{h:016x}");
            assert!(stripped_gone_of(h), "missing guarded fallback: {h:016x}");
        }
        assert_eq!(
            super::rule_of(0x2620_6188_6907_2a85),
            Some(super::Rule::LanePairs),
            "constant-cost RT local shadow classifier paired by default"
        );
        // The four other #432 routes, plus the translated fallback for plain Cascades.
        for h in [0xf133e35efed2a48a, 0x20b78ee12ecdb57d, 0xce79e9eba7ae0348,
                  0xfa0bd10a35bfef3c, 0x191ecaed66eea3b1] {
            assert_eq!(super::rule_of(h), None, "{h:016x}");
            assert!(stripped_gone_of(h), "missing guarded form: {h:016x}");
        }
    }

    #[test]
    fn parses_profile_specs() {
        use super::{OptProfile, parse_profile_spec};
        let spec = "# comment\n922e1d0ee1e19a85=BalancedSinkRemat\n0xbba90b2f00000001 = agg, *=Standard\n";
        let parsed = parse_profile_spec(spec);
        assert_eq!(
            parsed.map.get(&0x922e1d0ee1e19a85),
            Some(&OptProfile::BalancedSinkRemat)
        );
        assert_eq!(
            parsed.map.get(&0xbba90b2f00000001),
            Some(&OptProfile::Aggressive)
        );
        assert_eq!(parsed.wildcard, Some(OptProfile::Standard));
    }
}

#[cfg(test)]
mod native_taau_tests {
    use super::*;

    #[test]
    fn responsive_resolve_changes_only_the_known_blend_literal() {
        for (len, key, at) in [
            (15616, 0x6a1b_6cf6_1f31_01fe, 0x363c),
            (7552, 0x259c_bf58_68b3_b5da, 0x16bc),
        ] {
            assert_eq!(taau_history_rules(len, key, false).count(), 0);
            assert_eq!(taau_history_rules(len + 4, key, true).count(), 0);
            assert_eq!(taau_history_rules(len, key ^ 1, true).count(), 0);
            let mut original = vec![0u8; len];
            original[at..at + 4].copy_from_slice(&0.98_f32.to_le_bytes());
            let mut edited = original.clone();
            apply_code_rules(&mut edited, taau_history_rules(len, key, true));
            assert_eq!(&edited[at..at + 4], &0.90_f32.to_le_bytes());
            assert_eq!(&edited[..at], &original[..at]);
            assert_eq!(&edited[at + 4..], &original[at + 4..]);
            assert!(feed_replacements(&mut Feed(blake3::Hasher::new()), taau_history_rules(len, key, true)));
            assert!(!feed_replacements(&mut Feed(blake3::Hasher::new()), taau_history_rules(len, key, false)));
        }
    }

    #[test]
    fn crisp_native_profile_keeps_the_nominal_lobe_bounded() {
        let key = 0xb303_3842_acf0_677b;
        let crisp = select_taau_sharp(Some("crisp"));
        let soft = select_taau_sharp(Some("soft"));
        let coefficient = |r: &Code| -f32::from_bits(r.words[0]);
        for profile in [crisp, soft] {
            assert_eq!(profile.len(), 2);
            assert!(coefficient(&profile[0]) > 0.0);
            assert!(coefficient(&profile[1]) > 0.0);
            assert!(coefficient(&profile[0]) + coefficient(&profile[1]) <= 0.20);
        }
        let mut a = Feed(blake3::Hasher::new());
        let mut b = Feed(blake3::Hasher::new());
        assert!(feed_replacements(&mut a, taau_sharp_rules(768, key, crisp)));
        assert!(feed_replacements(&mut b, taau_sharp_rules(768, key, soft)));
        assert_ne!(a.0.finalize(), b.0.finalize());
        assert_eq!(taau_sharp_rules(768, key ^ 1, crisp).count(), 0);
    }

    #[test]
    fn native_sharpen_is_explicit_and_exactly_scoped() {
        for value in [None, Some("off"), Some("default"), Some("unknown")] {
            assert!(select_taau_sharp(value).is_empty());
        }
        let profile = select_taau_sharp(Some("soft"));
        assert_eq!(profile.len(), 2);
        let key = 0xb303_3842_acf0_677b;
        assert_eq!(taau_sharp_rules(768, key, profile).count(), 2);
        assert_eq!(taau_sharp_rules(772, key, profile).count(), 0);
        assert_eq!(taau_sharp_rules(768, key ^ 1, profile).count(), 0);
        let mut bytes = vec![0u8; 768];
        apply_code_rules(&mut bytes, taau_sharp_rules(768, key, profile));
        assert_eq!(&bytes[0x1ec..0x1f0], &(-0.10_f32).to_le_bytes());
        assert_eq!(&bytes[0x20c..0x210], &(-0.05_f32).to_le_bytes());
        let mut feed = Feed(blake3::Hasher::new());
        assert!(feed_replacements(&mut feed, taau_sharp_rules(768, key, profile)));
        assert!(!feed_replacements(&mut Feed(blake3::Hasher::new()), taau_sharp_rules(768, key ^ 1, profile)));
    }
}

#[cfg(test)]
mod native_taau_detail_tests {
    use super::*;

    #[test]
    fn exact_program_scoping_and_no_overlaps() {
        let cases = [
            (TAAU_SPATIAL_DETAIL, 768, 0xc0a208da32de12e2, 8),
            (TAAU_SUBPIXEL_DETAIL, 7552, 0x259cbf5868b3b5da, 8),
            (TAAU_SUBPIXEL_DETAIL, 15616, 0x6a1b6cf61f3101fe, 8),
            (TAAU_HISTORY_DETAIL, 7552, 0x259cbf5868b3b5da, 1),
            (TAAU_HISTORY_DETAIL, 15616, 0x6a1b6cf61f3101fe, 1),
            (TAAU_SHARP_DETAIL, 768, 0xb3033842acf0677b, 3),
        ];
        for (rules, len, key, count) in cases {
            let matching = |r: &&Code| r.len == len && r.fnv == key;
            let selected: Vec<_> = rules.iter().filter(matching).collect();
            assert_eq!(selected.len(), count);
            assert_eq!(rules.iter().filter(|r| r.len == len && r.fnv == key ^ 1).count(), 0);
            let mut last = 0;
            let mut actual = vec![0xabu8; len];
            for r in &selected {
                assert!(r.from >= last && r.to <= len);
                assert_eq!(r.to - r.from, 4 * r.words.len());
                last = r.to;
            }
            apply_code_rules(&mut actual, selected.iter().copied());
            for (at, word) in actual.chunks_exact(4).enumerate() {
                let expected = selected.iter().find(|r| r.from <= at * 4 && at * 4 < r.to)
                    .map_or(0xababababu32, |r| r.words[at - r.from / 4]);
                assert_eq!(u32::from_le_bytes(word.try_into().unwrap()), expected);
            }
            let mut f = Feed(blake3::Hasher::new());
            assert!(feed_replacements(&mut f, selected.iter().copied()));
        }
        for r in TAAU_SUBPIXEL_DETAIL {
            assert!(TAAU_HISTORY_DETAIL.iter().all(|h| r.fnv != h.fnv || r.to <= h.from || h.to <= r.from));
            assert!(TAAU_HISTORY_RESPONSIVE.iter().all(|h| r.fnv != h.fnv || r.to <= h.from || h.to <= r.from));
        }
    }

    #[test]
    fn native_taau_adaptive_history_scoping_encoding_and_cache_identity() {
        let adaptive = select_taau_history(Some("adaptive"));
        for (len, key) in [(15616, 0x6a1b6cf61f3101fe), (7552, 0x259cbf5868b3b5da)] {
            let selected: Vec<_> = taau_selected_history_rules(len, key, adaptive).collect();
            assert_eq!(selected.len(), 2);
            assert_eq!(taau_selected_history_rules(len + 4, key, adaptive).count(), 0);
            assert_eq!(taau_selected_history_rules(len, key ^ 1, adaptive).count(), 0);
            assert!(selected[0].to <= selected[1].from);
            for r in &selected {
                assert_eq!(r.to - r.from, 4 * r.words.len());
                assert!(r.to <= len);
                assert!(TAAU_SUBPIXEL_DETAIL.iter().all(|other| other.fnv != key || r.to <= other.from || other.to <= r.from));
                let code: Vec<u8> = r.words.iter().copied().chain([0xbf810000u32])
                    .flat_map(u32::to_le_bytes).collect();
                let decoded = crate::gfx10::decode(&code).expect("adaptive resolve instructions decode");
                assert_eq!(decoded.last().unwrap().offset, 4 * r.words.len());
                assert_eq!(decoded.last().unwrap().name(), Some("s_endpgm"));
                assert_eq!(decoded.iter().map(|i| i.words.len()).sum::<usize>(), r.words.len() + 1);
            }
            // The mutually exclusive history profiles change only this shader's cache key.
            let mut digests = std::collections::HashSet::new();
            for profile in ["responsive", "detail", "adaptive"] {
                let mut feed = Feed(blake3::Hasher::new());
                assert!(feed_replacements(&mut feed, taau_selected_history_rules(len, key, select_taau_history(Some(profile)))));
                assert!(digests.insert(*feed.0.finalize().as_bytes()));
            }
        }
        assert!(select_taau_history(None).is_empty());
        assert!(select_taau_history(Some("off")).is_empty());
        assert!(select_taau_history(Some("unknown")).is_empty());
    }

    #[test]
    fn native_taau_adaptive_history_preserves_bounds_and_rejection() {
        // Mirrors the final existing med3, including negative B, rather than
        // presuming a positive bound or specific values of the title constants.
        fn med(a: f64, b: f64, c: f64) -> f64 {
            c.clamp(a.min(b), a.max(b))
        }
        fn adaptive(b0: f64, bound: f64, t: f64, q: f64) -> f64 {
            med(0.0, bound, (bound - b0).mul_add((t*q).clamp(0.0, 1.0), b0))
        }
        for bound in [-1.0f64, -0.5, 0.0, 0.25, 0.5, 1.0] {
            for b0 in [-1.5f64, -0.25, 0.0, 0.1, 0.5, 0.95, 1.5] {
                for t in [-0.5f64, 0.0, 0.25, 0.5, 1.0, 1.5] {
                    assert_eq!(adaptive(b0, bound, t, 0.0), med(0.0, bound, b0));
                    let mut previous = adaptive(b0, bound, t, 0.0);
                    for i in 1..=100 {
                        let q = f64::from(i)/100.0;
                        let w = adaptive(b0, bound, t, q);
                        assert!(w.is_finite() && w >= bound.min(0.0) && w <= bound.max(0.0));
                        // Increasing agreement only moves the result toward
                        // the original bound, never away or beyond it.
                        assert!((bound-w).abs() <= (bound-previous).abs() + 1e-12);
                        previous = w;
                    }
                }
                assert_eq!(adaptive(b0, bound, 1.0, 1.0), bound);
            }
        }
    }

    // Mirrors the polynomial sequence changed in the three programs.
    fn cubic(t: f64, a: f64) -> [f64; 4] {
        let l = (-a) * (2.0*t*t - t*t*t - t);
        let r = (-a) * t * (t*t - t);
        let c0 = 1.0 + (a+2.0)*t*t*t - (a+3.0)*t*t;
        [l, c0, 1.0-r-l-c0, r]
    }
    #[test]
    fn cubic_preserves_dc_and_integer_samples() {
        for a in [-0.5, -1.0] {
            assert_eq!(cubic(0.0,a), [0.0,1.0,0.0,0.0]);
            assert_eq!(cubic(1.0,a), [0.0,0.0,1.0,0.0]);
            for i in 0..=1024 {
                let t = f64::from(i)/1024.0;
                let w = cubic(t,a);
                let rev = cubic(1.0-t,a);
                assert!((w.iter().sum::<f64>()-1.0).abs() < 1e-12);
                for k in 0..4 { assert!((w[k]-rev[3-k]).abs() < 1e-12); }
                assert!(w[0] <= 0.0 && w[3] <= 0.0 && w[1]+w[2] >= 1.0);
            }
        }
        assert!(cubic(0.5,-1.0)[0] < cubic(0.5,-0.5)[0]);
    }

    #[test]
    fn native_taau_clarity_levels_are_bounded_and_cache_distinct() {
        let levels = ["clarity-0", "clarity-25", "clarity-50", "clarity-75", "clarity-100"];
        let key = 0xb3033842acf0677b;
        let mut previous = -1.0f64;
        let mut digests = std::collections::HashSet::new();
        for level in levels {
            let rules = select_taau_sharp(Some(level));
            assert_eq!(rules.len(), 2);
            assert_eq!(rules[0].from, 0x1ec);
            assert_eq!(rules[1].from, 0x20c);
            assert_eq!(rules[1].words, &[0]);
            assert_eq!(taau_sharp_rules(768, key ^ 1, rules).count(), 0);
            assert_eq!(taau_sharp_rules(772, key, rules).count(), 0);
            let peak = -f64::from(f32::from_bits(rules[0].words[0]));
            assert!(peak > previous && peak <= 0.210001);
            previous = peak;
            for i in 0..=1000 {
                let ratio = f64::from(i) / 1000.0;
                let w = -peak * ratio.sqrt();
                assert!(w.is_finite() && w <= 0.0 && 1.0 + 4.0*w >= 0.159);
            }
            let mut feed = Feed(blake3::Hasher::new());
            assert!(feed_replacements(&mut feed, taau_sharp_rules(768, key, rules)));
            assert!(digests.insert(*feed.0.finalize().as_bytes()));
        }
        let recommended = -f64::from(f32::from_bits(TAAU_CLARITY_75[0].words[0]));
        for ratio in [0.25f64, 0.5, 0.75] {
            assert!(recommended * ratio.sqrt() > 0.21 * ratio);
        }
    }

    #[test]
    fn detail_sharpen_has_bounded_lobe_and_positive_denominator() {
        let r = select_taau_sharp(Some("detail"));
        assert_eq!(r.len(), 3);
        assert_eq!(r[1].words, &[0]);
        assert_eq!(r[2].words, &[0xd5078012, 0x00022912]);
        let base = f64::from(f32::from_bits(r[0].words[0]));
        for i in 0..=1000 {
            let ratio = f64::from(i)/1000.0;
            let w = base*ratio;
            assert!(w >= -0.211 && w <= 0.0);
            assert!(1.0+4.0*w >= 0.159);
        }
    }
}
