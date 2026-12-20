# quest1-stream-tune.ps1: shows, and on request sets, the PC's Steam Link VR settings that decide how heavy the stream
# is for the Quest 1's decoder (docs/streaming.md, "Settings on the PC").
#
#   powershell -ExecutionPolicy Bypass -File quest1-stream-tune.ps1                 # show only, changes nothing
#   powershell -ExecutionPolicy Bypass -File quest1-stream-tune.ps1 -Preset smooth # lowest decode time and latency
#   powershell -ExecutionPolicy Bypass -File quest1-stream-tune.ps1 -Preset quality
#   powershell -ExecutionPolicy Bypass -File quest1-stream-tune.ps1 -Preset soft    # balanced, less sharpening (blocky edges)
#   powershell -ExecutionPolicy Bypass -File quest1-stream-tune.ps1 -Preset native  # no inset: two even views (Ada/Ampere 1344, Turing 1280)
#   powershell -ExecutionPolicy Bypass -File quest1-stream-tune.ps1 -Preset detail # widen the inset only
#   powershell -ExecutionPolicy Bypass -File quest1-stream-tune.ps1 -Preset sharp   # the sharpest at no decoder cost
#   powershell -ExecutionPolicy Bypass -File quest1-stream-tune.ps1 -Restore        # puts the last backup back
#
# Why: the PC alone sizes the stream. With `driver_vrlink/automaticStreamFormatWidth` on, the PC picks the Steam
# Frame's 1280 per view, which its GPU allows from Turing on (Ampere and Ada: up to 1344). The Quest 1's decoder (venus)
# keeps up with ~1088-1152 at 72 Hz; at 1280 every frame comes "DecodeSlow", frames queue in the decoder, and the PC's
# sender throttles on the unacknowledged frames (docs/streaming.md, "Stalls with a lagging game"). On a Pascal PC (the
# development PC, 2026-11-16) the GPU's own cap is 1024, so this never showed there.
# The 10-bit stream (the PC's default for a Frame) goes through venus's split mode: 12.7 ms from packet to frame against
# 11.0 ms in 8 bits at the same frame size (2026-11-11), against a frame every 13.9 ms. 8 bits costs a little banding in
# dark gradients.
#
# SteamVR writes steamvr.vrsettings back when it exits, so the settings are changed only while it is closed. A copy of
# the file is kept next to it (steamvr.vrsettings.quest1-<time>.bak) before each change. Only the keys below are
# touched; every other setting is kept as it is.
param(
    [ValidateSet('smooth', 'balanced', 'quality', 'sharp', 'soft', 'native', 'detail')] [string]$Preset = '',
    [ValidateSet(960, 1024, 1280, 1344)] [int]$Width = 1024,
    [switch]$Restore,
    [string]$SteamPath = ''
)
$ErrorActionPreference = 'Stop'
if ($Restore -and $Preset) { throw 'Choose either -Restore or -Preset' }
if ($PSBoundParameters.ContainsKey('Width') -and !$Preset) { throw '-Width requires -Preset' }
if ($Preset -eq 'native' -and !$PSBoundParameters.ContainsKey('Width')) { $Width = 1344 }
if ($Preset -ne 'native' -and $Width -gt 1024) { throw '-Width above 1024 is for -Preset native only (four views of 1280 are too slow for the headset)' }
if ($Preset -eq 'detail' -and $PSBoundParameters.ContainsKey('Width')) { throw 'detail preserves the stream width' }

# Change one variable at a time. Use -Width 960 with the same preset if DecodeSlow stays high.
$profiles = @{
    # Keep the existing encoder, bandwidth policy, sharpening and refresh rate for A/B tests.
    detail   = @{ steamvr = [ordered]@{ preferredFoveatedAngle = 16 } }
    smooth   = @{ vrlink = [ordered]@{ automaticStreamFormatWidth = $false; streamFormatWidth = $Width; '10bit' = $false
                                       targetBandwidth = 130; useSharpening = $true }
                  steamvr = [ordered]@{ preferredFoveatedAngle = 0 } }
    balanced = @{ vrlink = [ordered]@{ automaticStreamFormatWidth = $false; streamFormatWidth = $Width; '10bit' = $false
                                       targetBandwidth = 160; useSharpening = $true }
                  steamvr = [ordered]@{ preferredFoveatedAngle = 0 } }
    quality  = @{ vrlink = [ordered]@{ automaticStreamFormatWidth = $false; streamFormatWidth = $Width; '10bit' = $true
                                       targetBandwidth = 180; useSharpening = $true }
                  steamvr = [ordered]@{ preferredFoveatedAngle = 8 } }
    # The same stream size as balanced, its detailed centre 16 degrees wider, where it matches the panels' ~15 px/deg
    # (2026-12-13: 71.5-71.8 fps on the headset with the simulator, as with the normal centre), and more sharpening.
    # 2026-12-20: balanced with only the PC's sharpening lowered (0.65 -> 0.3), for edges that look blocky or bold:
    # the PC's CAS also sharpens the encoder's block edges, and the headset magnifies each 1024 view ~1.4x after it.
    # Not measured yet. The bitrate stays: more bytes a frame cost venus ~1.5 ms per 100 kB, so more is slower, not cleaner.
    soft     = @{ vrlink = [ordered]@{ automaticStreamFormatWidth = $false; streamFormatWidth = $Width; '10bit' = $false
                                       targetBandwidth = 160; useSharpening = $true; sharpeningStrength = 0.3 }
                  steamvr = [ordered]@{ preferredFoveatedAngle = 0 } }
    # 2026-12-20: no inset (`foveationMode` 1): two even views, each eye's picture magnified ~1.07x instead of ~1.4x. The
    # headset's decoder takes ~330 Mpixel/s (vdectest, 1024-1440 per view): two views of 1344 are 3.6 Mpixel a frame, which fits
    # 72 Hz (four views of 1024 are 4.2). The PC caps the view by GPU: Pascal 1024, Turing 1280, Ampere and Ada 1344
    # (docs/streaming.md). Not measured on a stream yet.
    native   = @{ vrlink = [ordered]@{ automaticStreamFormatWidth = $false; streamFormatWidth = $Width; '10bit' = $false
                                       targetBandwidth = 180; useSharpening = $true; sharpeningStrength = 0.3
                                       foveationMode = 1 } }
    sharp    = @{ vrlink = [ordered]@{ automaticStreamFormatWidth = $false; streamFormatWidth = $Width; '10bit' = $false
                                       targetBandwidth = 160; useSharpening = $true; sharpeningStrength = 0.6 }
                  steamvr = [ordered]@{ preferredFoveatedAngle = 16 } }
}
# Shown whether set or not: the keys above, and those worth knowing when reading a session's logs.
$showVrlink = @('automaticStreamFormatWidth', 'streamFormatWidth', '10bit', 'automaticBandwidth', 'targetBandwidth', 'useSharpening',
                'sharpeningStrength',
                'maxVideoQueueLatencyUs', 'foveationMode')
$showSteamvr = @('preferredFoveatedAngle', 'enableLinuxVulkanAsync', 'motionSmoothing')

function Find-Steam {
    if ($SteamPath) { return $SteamPath }
    foreach ($k in 'HKCU:\Software\Valve\Steam', 'HKLM:\SOFTWARE\WOW6432Node\Valve\Steam') {
        $v = Get-ItemProperty -Path $k -ErrorAction SilentlyContinue
        if ($v -and $v.SteamPath) { return ($v.SteamPath -replace '/', '\') }
        if ($v -and $v.InstallPath) { return $v.InstallPath }
    }
    throw 'Steam not found; give its folder with -SteamPath'
}

function Get-Prop($obj, [string]$name) {
    if ($null -eq $obj) { return $null }
    $p = $obj.PSObject.Properties[$name]
    if ($p) { return $p.Value } else { return $null }
}

function Set-Prop($obj, [string]$name, $value) {
    if ($obj.PSObject.Properties[$name]) { $obj.$name = $value }
    else { $obj | Add-Member -NotePropertyName $name -NotePropertyValue $value }
}

function Show-Section($cfg, [string]$section, [string[]]$keys, $defaults) {
    "[$section]"
    $s = Get-Prop $cfg $section
    foreach ($k in $keys) {
        $v = Get-Prop $s $k
        $d = Get-Prop $defaults $k
        $vs = if ($null -eq $v) { '(not set)' } else { "$v" }
        $ds = if ($null -eq $d) { '' } else { "   default: $d" }
        '  {0,-28} {1}{2}' -f $k, $vs, $ds
    }
}

$steam = Find-Steam
$file = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath((Join-Path $steam 'config\steamvr.vrsettings'))
if (-not (Test-Path $file)) { throw "No ${file}: start SteamVR once on this PC first" }

# Valve's defaults for driver_vrlink, read from the installed SteamVR (shown for comparison, never changed)
$vrlinkDefaults = $null
$steamvrDefaults = $null
foreach ($lib in @(Join-Path $steam 'steamapps\common\SteamVR')) {
    $d = Join-Path $lib 'drivers\vrlink\resources\settings\default.vrsettings'
    if (Test-Path $d) { $vrlinkDefaults = Get-Prop (Get-Content $d -Raw | ConvertFrom-Json) 'driver_vrlink' }
    $d = Join-Path $lib 'resources\settings\default.vrsettings'
    if (Test-Path $d) { $steamvrDefaults = Get-Prop (Get-Content $d -Raw | ConvertFrom-Json) 'steamvr' }
}

if ($Restore) {
    $bak = Get-ChildItem -Path (Split-Path $file) -Filter 'steamvr.vrsettings.quest1-*.bak' |
           Sort-Object Name -Descending | Select-Object -First 1
    if (-not $bak) { throw 'No backup made by this script was found' }
}

if ($Preset -or $Restore) {
    $running = Get-Process -Name vrserver, vrcompositor, vrmonitor -ErrorAction SilentlyContinue
    if ($running) { throw 'SteamVR is running: close it first (it writes its settings back when it exits)' }
}

if ($Restore) {
    Copy-Item -LiteralPath $bak.FullName -Destination $file -Force
    "Restored $($bak.Name)"
}

$cfg = Get-Content -LiteralPath $file -Raw -Encoding UTF8 | ConvertFrom-Json

if ($Preset) {
    $stamp = Get-Date -Format 'yyyyMMdd-HHmmssfffffff'
    $p = $profiles[$Preset]
    # SteamVR defaults to automatic bandwidth even when targetBandwidth is present.
    $sections = [ordered]@{ steamvr = $p.steamvr }
    if ($p.vrlink) {
        $p.vrlink['automaticBandwidth'] = $false
        $sections['driver_vrlink'] = $p.vrlink
    }
    foreach ($name in $sections.Keys) {
        $sec = Get-Prop $cfg $name
        if ($null -eq $sec) { $sec = New-Object PSObject; Set-Prop $cfg $name $sec }
        $want = $sections[$name]
        foreach ($k in $want.Keys) { Set-Prop $sec $k $want[$k] }
    }
    # SteamVR reads the file as UTF-8 without a byte order mark
    $json = $cfg | ConvertTo-Json -Depth 32
    $tmp = "$file.quest1-$stamp.tmp"
    [System.IO.File]::WriteAllText($tmp, $json, (New-Object System.Text.UTF8Encoding $false))
    [System.IO.File]::Replace($tmp, $file, "$file.quest1-$stamp.bak")
    "Profile '$Preset' written to $file (backup: steamvr.vrsettings.quest1-$stamp.bak)"
    ''
}

"Steam Link VR settings in $file"
Show-Section $cfg 'driver_vrlink' $showVrlink $vrlinkDefaults
Show-Section $cfg 'steamvr' $showSteamvr $steamvrDefaults
if ($vrlinkDefaults) {
    ''
    'Every driver_vrlink key SteamVR knows (its defaults), for reference:'
    $vrlinkDefaults.PSObject.Properties | ForEach-Object { '  {0,-40} {1}' -f $_.Name, $_.Value }
}
$auto = Get-Prop (Get-Prop $cfg 'driver_vrlink') 'automaticStreamFormatWidth'
if ($auto -ne $false) {
    ''
    'Note: automaticStreamFormatWidth is not off. On an NVIDIA Turing or newer GPU the PC then streams 1280 per view,'
    'more than the Quest 1 decodes at 72 Hz. Run with -Preset balanced (or smooth) to fix it at 1024.'
}
