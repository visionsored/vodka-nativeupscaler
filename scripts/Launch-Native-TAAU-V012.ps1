#requires -Version 5.1
# Place this script next to vodka-launcher.exe in the isolated portable release.
[CmdletBinding()]
param(
    [ValidateSet('detail','off')][string]$Reconstruction = 'detail',
    [ValidateSet('adaptive','detail','responsive','off')][string]$History = 'adaptive',
    [ValidateSet('detail','off')][string]$Subpixel = 'detail',
    [ValidateSet('clarity-0','clarity-25','clarity-50','clarity-75','clarity-100','detail','crisp','soft','off')][string]$Sharpen = 'clarity-75'
)
$ErrorActionPreference = 'Stop'
if (Get-Process -Name 'vodka-launcher' -ErrorAction SilentlyContinue) {
    throw 'Close all VODKA launchers first so Play inherits the selected profile.'
}
$launcher = Join-Path $PSScriptRoot 'vodka-launcher.exe'
if (-not (Test-Path -LiteralPath $launcher -PathType Leaf)) {
    throw 'Place this script beside the portable release vodka-launcher.exe.'
}
$env:VODKA_TAAU_RECONSTRUCTION = $Reconstruction
$env:VODKA_TAAU_HISTORY = $History
$env:VODKA_TAAU_SUBPIXEL = $Subpixel
$env:VODKA_TAAU_NATIVE_SHARPEN = $Sharpen
$env:VODKA_TAAU_LOG = '1'
Remove-Item Env:VODKA_TAAU_SHARPEN, Env:VODKA_TAAU_SHARPEN_COMPOSITE -ErrorAction SilentlyContinue
Write-Host 'Select Game Default (TAAU), Series S, 2560x1440 output, 1/1 render scale; FG and Frame Warp off. Set Native TAAU sharpness and temporal reconstruction to Auto for script overrides, then Play.'
Write-Host "Profiles: spatial=$Reconstruction history=$History subpixel=$Subpixel sharpen=$Sharpen"
Start-Process -FilePath $launcher -WorkingDirectory $PSScriptRoot -Wait
