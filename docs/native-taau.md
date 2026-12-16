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
