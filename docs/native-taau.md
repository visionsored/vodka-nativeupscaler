# Native TAAU — V0.1 investigation

Base: upstream VODKA v0.7.6. Scope: retain the game's own temporal reconstruction
(mode 6) and its memory advantages. No shader or rendering changes in this phase.

## Confirmed from source

- `apps/larp/src/hooks.rs`: the stock mode is 6; the external FidelityFX
  dispatch is mode 7. The existing external size detour deliberately leaves
  the native path alone.
- `crates/larp-game/src/settings.rs`: existing `scaling_mode` is the title's
  own advancedGraphics.scalingMode field (offset 0x594), with discrete ratios.
  This is the first route to investigate for V0.2; actual native dimensions
  must be measured, not inferred from the setting.
- `crates/larp-ultrawide/src/patches.rs`: the title's 2/3 scale immediate is
  known, but a general binary patch to it must also account for both size
  queries, lighting tiles, frame reset and render pools. Do not patch blindly.
- `crates/larp-gpu/src/shader_replace.rs`: hash-based replacement requires the
  original binding interface and write contract.
- `crates/larp-gpu/src/dlssfg.rs`: FG captures depth and motion vectors at the
  external dispatch. Native TAAU does not provide that callback.

## Capture (diagnostics build only)

Use a separate capture run, not a performance benchmark. Set Series X,
2560x1440, Game Default (TAAU), FG off, Reflex 2 off, and stock title scale.
Start a diagnostics build (the existing `diagnostics` Cargo feature) with:

```powershell
$env:LARP_CAPTURE = Join-Path $PWD 'taau-capture'
New-Item -ItemType Directory -Force $env:LARP_CAPTURE | Out-Null
$env:LARP_CAPTURE_OPS_ONLY = '1'
Remove-Item Env:LARP_DUMP_TARGETS, Env:LARP_DUMP_DRAW_BYTES, Env:LARP_CAPTURE_WORLD -ErrorAction SilentlyContinue
```

Launch the diagnostic core with those variables inherited. Once in the world,
press F7 to record operation metadata. This opt-in switch suppresses the
picture, target, cells and buffer readbacks; it still writes operation
listings, which can add CPU/file I/O overhead. Do not leave it enabled during
performance tests. Capture the same camera/scene with DLSS Quality and FG
off in a different folder for comparison. Take a separate normal benchmark
with capture disabled and existing GPU timing/VRAM diagnostics as needed.

```powershell
python scripts/native_taau_scan.py .\taau-capture --output 2560x1440 --render 1707x960 > taau-candidates.json
```

The nominal 2/3 size is 1707x960; adjust to the actual captured size if
aligned differently. The scanner finds operations with render-sized reads
and output-sized writes, and highlights output-sized reads. These are only
candidates. Inspect the complete `frame-*-ops.txt`, translated shader
bindings and constants, and use targeted captures to prove the actual
color/history/depth/motion-vector roles. An empty shortlist is not evidence
of absence (bindless resources may not be visible).

## Gate for later phases

Do not make shader substitutions until their hashes, stages, resource
identities, formats, lifetimes and synchronization have been established.
Do not enable independent FG by removing the upscaler guard: missing or stale
motion/depth inputs must fail closed. No unrelated changes, extra full-size
history allocations or save-file changes. Preserve stock TAAU by default.

V0.1 has added diagnostics and a shortlist tool; no game capture or GPU
timing has been collected here. The exact native TAAU shader is unconfirmed.

## V0.2 — native scale control

Upstream already had a title-side ratio control hidden in Advanced. This
phase promotes the existing `scaling_mode` field to Upscaling & Frame Gen,
labels it TAAU render scale and disables the launcher control when an
external upscaler is selected. It retains the existing settings.ini key,
enum values, frame-reset path and F10 control, rather than inventing a
second scaling parameter or applying raw game code patches.

Example settings in the existing picture section:

```ini
upscaler = off
scaling_mode = 3/4
```

Auto/default leaves the title alone. Try 1/2 (50%), 2/3 (66.7%),
3/4 (75%) and 4/5 (80%) before higher ratios. These are the game's existing
enum selections, not a guarantee of effective TAAU dispatch dimensions.
Use the V0.1 capture to verify both dimensions and allocation behavior.
No new custom ratios, render-pool modifications or forced native overrides
have been implemented. Existing high ratios are unchanged and are not
certified to fit the 8 GB budget. The stock setting remains the fallback.
Unit coverage checks enum mapping/default behavior; no live validation
has taken place.

V0.2 also avoids the normal present's listed-frame synchronization when
metadata-only capture is selected.

## V0.3 — opt-in, display-domain sharpening prototype

This is a low-memory **presentation** sharpener, not a modification to
the TAAU resolve or its history. It uses a separate RCAS-style pixel entry
point on the existing plane draw pipeline and writes directly into the
existing swap-chain back buffer instead of copying the scene into it.
The normalized SDR/PQ neighborhood bounds prevent overshoot beyond the
source samples. Alpha is preserved. No additional full-frame texture or
history buffer is allocated by this path. GPU time may nevertheless rise
(five texture loads, arithmetic and a draw instead of a copy); the
source is returned to its original layout before the ordinary present
path continues. Unsupported source formats, PSO failure, FG/warp paths
and disabled settings retain the existing copy path.

Off by default. Launch-time opt-in:

```powershell
$env:VODKA_TAAU_SHARPEN = '0.25'
```

With a separate UI plane, sharpening happens before that UI is composited.
Series X normally has one plane and has already composited its HUD;
the sharpener deliberately does nothing there unless you explicitly accept
sharpening the combined picture:

```powershell
$env:VODKA_TAAU_SHARPEN_COMPOSITE = '1'
```

That second switch is a temporary display-only option, not a claim that
the pre-HUD target has been identified. For clean HUDless sharpening on
the one-plane path and for V0.4–V0.6, identify the actual native passes
and their inputs from a V0.1 capture. The presentation shader is not
expected to alter motion rejection or eliminate temporal ghosting.
This prototype has not been compiled or run on D3D12 here.

## V0.3 native pass refinement (after shader upload)

Static inspection of the supplied compiled native and translated shader
containers establishes the exact five-tap CS_TAA2_Sharpen program. It
reads a color texture, an exposure-like scalar texture and existing
constant buffers, and writes one RGBA UAV. Its original lobe is
`-(0.125 + 0.075 * title_strength) * sqrt(local_contrast_ratio)`.
The existing alpha/exposure transformations are preserved.

The optional native-only soft preset changes two float literals through the
existing exact-code replacement registry (length 768, FNV-1a
b3033842acf0677b). The shader itself continues to perform all of the work;
no extra dispatch, resource, memory allocation or presentation draw is
introduced. The existing per-program replacement digest separates cache
entries. The original code remains selected unless explicitly requested.

Direct core launch environment (before process start):

```powershell
$env:LARP_UPSCALER = 'off'
$env:VODKA_TAAU_NATIVE_SHARPEN = 'soft'
Remove-Item Env:VODKA_TAAU_SHARPEN -ErrorAction SilentlyContinue
```

This is a conservative A/B candidate, not a GPU-tested quality improvement.
The native pass has to execute for the preset to have an effect.
The display-only prototype is still available separately, but do not
combine it with the native filter during validation.

## V0.4 — responsive temporal blend experiment

Both CS_TAA2_Resolve containers were inspected as GFX10 machine code
and translated DXIL. Each has a 0.98 literal in the same conditional blend
between a current-neighborhood candidate and a reprojected, clipped
candidate. The clamp and all existing rejection tests remain in place.
The responsive preset changes that literal to 0.90 in each exact program,
without touching its six output bindings, motion-vector or depth inputs,
history formats, entity masks, frame statistics, exposure or dispatch size.
The per-program cache digest includes the exact active replacement.

```powershell
$env:LARP_UPSCALER = 'off'
$env:VODKA_TAAU_HISTORY = 'responsive'
```

This is a narrow, statically grounded temporal-weight experiment. It is
not a new reconstruction algorithm or a measured ghosting fix. Reducing
the contribution of the reprojected candidate may reduce persistence
in the affected branch but can expose flicker or spatial softness. Validate
against stock at the same actual output and internal resolution. Keep
the original code with the variable unset. No extra GPU instructions
or resources are requested by the patch.

The two exact native code keys are 6a1b6cf61f3101fe (15616 bytes, literal
at 0x363c) and 259cbf5868b3b5da (7552 bytes, literal at 0x16bc). Both
original literals and their surrounding FMA instructions were confirmed
in the uploaded containers. Shader execution and Windows compilation
remain unverified.

## V0.5 — adaptive native sharpening profile and texture-detail guidance

The native sharpen pass is already contrast-adaptive. The new crisp
preset raises its base lobe magnitude from 0.125 to 0.15 and lowers the
strength coefficient from 0.075 to 0.045. For a title strength in [0,1],
the coefficient remains below the stock maximum (0.195 versus 0.20).
The local contrast modulation, exposure and alpha handling remain the
game's original logic. No new resource, pass, sample or history buffer is
added. This is a new tuning profile, not a new adaptive algorithm; its
runtime effect and visual quality still require validation.

```powershell
$env:LARP_UPSCALER = 'off'
$env:VODKA_TAAU_NATIVE_SHARPEN = 'crisp'
$env:VODKA_TAAU_HISTORY = 'responsive'
```

Texture detail: retain the existing explicit `LARP_MIP_BIAS` control rather
than introducing a second competing sampler modifier. A/B test with no
extra bias first, and separately with a small negative offset such as
-0.25 if VRAM and streaming headroom allow. The title's existing texture
LOD policy and streaming budgets remain unchanged by default. A negative
bias can raise texture demand or aliasing and is not a free performance
optimization. Do not combine with the old display sharpener by default.

All presets require a direct native-only launch, are independently opt-in,
and are keyed into the existing per-program code-rule cache digest.


## V0.6 research: independent frame generation (not yet enabled)

Static analysis establishes the two TAA2 resolve variants, but not the
actual depth and motion-vector resources or their coordinate convention,
jitter, active extents, reset/cut behavior or camera timing. The existing
external-upscaler FG handoff requires those exact values. Do not remove
its guard or fabricate guide metadata.

A diagnostics build now logs the six identified native programs' actual
title-side descriptor bindings, promoted mappings, dimensions and formats
in the existing on-demand operation capture. Bounded CPU constant
snapshots may be stale for deferred writes. Metadata-only mode skips the
pixel readback probe. No FG backend is enabled or guide copies allocated
by this addition.

For an isolated diagnostic run set `LARP_CAPTURE` to an existing empty
directory, `LARP_CAPTURE_OPS_ONLY=1`, `VODKA_TAAU_GUIDE_CAPTURE=1`,
`LARP_UPSCALER=off`. Leave shader-tuning variables unset for this run.
Use actual 2560x1440 output, frame warp off, and FG off. Press F7 in-world
while standing still, then once while moving the camera. Collect the
resulting `frame-*-ops.txt` and launcher/runtime log.
This is a binding investigation, not a performance benchmark or a completed
FG implementation. Build and runtime verification on Windows are pending.


## V0.7–V0.10 — native detail preview

All four stages are independently opt-in at process launch. They are
restricted to the exact GFX10 code keys extracted from the provided
Series X 1.0.2.1 shader dump. Stock shaders, other title builds and
external-upscaler launches keep their original code by default. No
additional texture samples, history surfaces or GPU render passes are
introduced by these edits. The existing per-program digest includes the
selected code rules.

| Version | Environment variable | Detail preset |
| --- | --- | --- |
| 0.7 | VODKA_TAAU_RECONSTRUCTION | sharper spatial cubic (a=-1 versus -0.5) |
| 0.8 | VODKA_TAAU_HISTORY | guarded blend literal 0.98 -> 0.85 (separate from responsive 0.90) |
| 0.9 | VODKA_TAAU_SUBPIXEL | sharper five-tap cubic reprojection, both resolve variants |
| 0.10 | VODKA_TAAU_NATIVE_SHARPEN | -0.21 * saturate(min/max), stronger on similar-luminance samples and reduced on high-contrast edges |

For V0.7 and V0.9 the polynomial for both axes changes coherently:
the two outer coefficients double, and the central polynomial changes
from 1 + 1.5*t^3 - 2.5*t^2 to 1 + t^3 - 2*t^2. Integer samples and
constant-signal normalization are preserved. The negative lobes can
cause ringing; this is a stronger cubic, not a neural reconstruction
algorithm. The spatial pass may not execute at 1/1; the temporal
reprojection still has fractional-pixel sampling even at native scale.

V0.10 uses a fixed profile strength instead of the title's sharpening
slider, bounds the ratio with a clamped multiply, preserves exposure
and alpha processing, and keeps 1+4*w >= 0.16 for finite inputs.
This is not a guarantee of halo-free output. The stronger low-contrast
response may accentuate fine texture or noise.

Select Game Default (TAAU) in the launcher before Play. Use the provided
Launch-Native-TAAU-V010.ps1 to enable all four options in an isolated
portable installation. The launcher explicitly pins LARP_UPSCALER=off
only when native is saved and these opt-in values are present; do not
switch upscalers mid-session. For A/B comparisons use the same camera
path, output resolution, render scale, texture settings and exposure,
and unset one variable at a time (or launch normally for the stock
baseline). Leave the optional presentation sharpener off.

The log reports selected rule counts for translated/cache-loaded target
shaders; a replacement shader can still supersede that code. Runtime
binding logs report actual resources, not just requested render scale.
These are experimental quality changes, not DLSS Preset M equivalence,
and Windows/GPU image quality must be tested. No memory/streaming
optimization or independent frame generation is included.


Run `powershell -NoProfile -File .\Launch-Native-TAAU-V010.ps1`
from the extracted portable directory, with all other VODKA launchers
closed. If PowerShell blocks the script solely because it was downloaded,
review its contents, then use a process-scoped execution-policy override.
For a control run: launch normally in a fresh terminal. For A/B comparisons
the script accepts `-Reconstruction off`, `-History responsive` or
`-History off`, `-Subpixel off`, and `-Sharpen crisp` or `-Sharpen off`.
Binding logs are opt-in and rate-limited per target program to one per
300 presented frames; they include title texture views and graphics
targets where resolvable. A successful bind means the pipeline was
prepared; it does not prove execution on the GPU. Use the existing
diagnostic operation capture when the recorded dimensions are ambiguous.


## V0.11 — native clarity control

The new profiles retain the game's original square-root contrast response and
set its peak negative lobe to 0, 0.14, 0.175, 0.20 or 0.21 for the 0/25/50/75/100
choices. V0.10 used 0.21 times the linear contrast ratio; V0.11 at 75% responds
more strongly to mid-contrast detail while keeping the maximum magnitude below
V0.10's. No new render pass, resource, texture read, model or history buffer is
added. This is native filter tuning, not a DLAA neural reconstruction model.
The V0.7–0.9 spatial, history and subpixel options are unchanged. Stronger
mid-contrast sharpening can also reveal noise, shimmer and ringing, especially
around thin foliage, text and bright lights; validate matched moving footage.

In the launcher, select **Game Default (TAAU)** and find **Native TAAU sharpness**
under Upscaling & Frame Gen. Auto uses the enhanced V0.7–V0.9 stages and 75%
clarity unless the launch script supplies explicit A/B values. Default restores
all four original native stages. Off removes the sharpen lobe while retaining
the enhanced reconstruction stages. The V0.10 option preserves the previous
linear-ratio filter. Explicit choices override only the sharpening script value
(except Default, which disables all four experimental stages). Changes require
a new game process. External upscaler selections do not receive these rules.
For direct core/benchmark launches, explicitly set LARP_UPSCALER=off and the
four VODKA_TAAU_* options; no launcher configuration is assumed by a direct run.
Use Launch-Native-TAAU-V011.ps1 with the launcher setting Auto for scripted A/B.

Only exact previously identified program hashes are modified; unsupported title
shaders retain stock behavior. The provided shader keys came from Series X
1.0.2.1, so verify actual matching and execution on Series S as well. A profile
change creates a different per-program shader cache digest; existing unrelated
cache entries remain usable. Do not delete the whole shader cache. No live
Windows/D3D12 image quality or performance measurement has been obtained for
this profile at commit time. Compare matched day/night scenes and motion on the
same resolution/console preset; do not infer quality equivalence from unmatched
PS5 Pro footage.


## V0.12 — confidence-gated temporal reconstruction

Unlike V0.11's sharpen filter, this changes the native **CS_TAA2_Resolve**
blend, before sharpening. The two original GFX10 instruction streams from the
user's local shader capture were decompressed and their code length and FNV-1a
verified (15616/6a1b6cf61f3101fe and 7552/259cbf5868b3b5da).
The original and replacement instructions were independently disassembled
with LLVM 19's gfx1030 disassembler. The rewritten ranges contain no direct
branch target. The original executable and shader capture are not distributed.

Both resolve variants already compute two saturated agreement gates and
multiply them to obtain a per-pixel factor q in [0,1]. They also compute a
branch factor t, a title-controlled blend b0 derived from q, and a final bound B.
V0.11 used the prior detail profile (target 0.85*B). V0.12 uses:

    q = saturate(gateA) * saturate(gateB)
    confidence = saturate(t*q)
    b = med3(0, B, b0 + confidence*(B-b0))

Here med3 is the title's existing median/clamp (valid even if B is negative).
At zero agreement the optional promotion toward the bound is removed; the
title's baseline blend is retained. At high agreement the original bound
can be reached. This is intended to let stable detail accumulate while
avoiding unconditional promotion of history in uncertain regions. The
specific physical meaning of every original gate input is not independently
validated; do not describe them as newly implemented depth/motion masks.
The original branch, neighborhood clipping, reprojected sampling, existing
history, output blend, resource bindings and stores are preserved. No
new history buffers, texture reads or GPU passes. The literal-FMA space is
reused to encode an agreement multiply and bound subtraction without
enlarging the programs. The prior V0.9 subpixel kernel is unchanged.

**Launcher:** Game Default (TAAU) > Native TAAU temporal reconstruction:
Auto/V0.12 = adaptive; V0.11 = previous detail blend; Default = original
history weighting. Sharpening remains an independent control; setting Native
TAAU sharpness to Default retains V0.11's full-stock compatibility behavior
and disables all four experimental stages. Restart the game to change
either launch-time control. For script A/B use Auto in both controls:

```powershell
.\Launch-Native-TAAU-V012.ps1 -History adaptive -Sharpen clarity-75
.\Launch-Native-TAAU-V012.ps1 -History detail -Sharpen clarity-75
.\Launch-Native-TAAU-V012.ps1 -History off -Sharpen clarity-75
```

For direct core launches explicitly pin LARP_UPSCALER=off and
VODKA_TAAU_HISTORY=adaptive, together with the existing reconstruction,
subpixel and sharpen profiles. The profiles are mutually exclusive and the
per-program cache digest includes their selected code words. Existing unrelated
cached shaders are retained; only affected shader variants may need recompilation.

### Validation limits

Tests check exact hash/length scoping, replacement range size, instruction
decoding, disjoint subpixel patches, distinct cache digests and mathematical
weight bounds. A mathematical invariant is not an image-quality measurement.
More history can still cause persistence or blur; less history can reveal
shimmer, particularly around foliage, fences and high-contrast night lights.
Check actual target-shader rule-count logs on Series S: the original capture
was from Series X 1.0.2.1, so a different shader hash remains stock. Compare
V0.11/V0.12 using identical 2560x1440 native 1/1 rendering, 75% sharpness,
same route, time of day and motion; include disocclusions, camera pans,
hair, foliage, thin wires, water and moving headlights. Use a separate
DLAA reference run if VRAM permits. No Windows gameplay/image-quality or
performance validation has been obtained for V0.12 at implementation time.
It is an experimental native temporal resolve improvement, not a neural
DLAA model or a verified match for DLAA.
