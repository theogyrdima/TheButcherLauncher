# Renders assets/icon.svg with headless Chrome at 1024px and builds assets/icon.ico + assets/icon_256.png.
$ErrorActionPreference = 'Continue'
$root = Split-Path -Parent $PSScriptRoot
$assets = Join-Path $root 'assets'
$chrome = @(
  'C:\Program Files\Google\Chrome\Application\chrome.exe',
  'C:\Program Files (x86)\Google\Chrome\Application\chrome.exe',
  'C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe',
  'C:\Program Files\Microsoft\Edge\Application\msedge.exe'
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $chrome) { throw 'Chrome/Edge not found' }

$html = Join-Path $assets '_icon_render.html'
@'
<!doctype html><html><head><meta charset="utf-8"><style>
html,body{margin:0;padding:0;background:transparent;overflow:hidden}
img{display:block;width:100vw;height:100vh}
</style></head><body><img src="icon.svg"></body></html>
'@ | Set-Content -Path $html -Encoding UTF8

$master = Join-Path $assets '_icon_master.png'
$tmp = Join-Path $env:TEMP 'mistrike-icon-build'
New-Item -ItemType Directory -Force $tmp | Out-Null
$profile = Join-Path $tmp 'profile_master'
$url = 'file:///' + ($html -replace '\\','/')
& $chrome --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=1 `
    --default-background-color=00000000 --window-size="1024,1024" --user-data-dir="$profile" `
    --screenshot="$master" "$url" 2>$null | Out-Null
if (-not (Test-Path $master)) { throw 'Failed to render icon master' }

& py (Join-Path $root 'scripts\build_icons.py') $master $assets
$code = $LASTEXITCODE
Remove-Item $html, $master -ErrorAction SilentlyContinue
if ($code -ne 0) { throw 'Icon build failed' }
Write-Host 'Icons built: assets/icon.ico, assets/icon_256.png'
