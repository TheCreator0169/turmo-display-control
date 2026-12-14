# Real run on the LCD: the Monitor reads a private settings.json (APPDATA points to a temp folder, so the user's
# own settings and lock are untouched) and the script changes it while the Monitor runs.
$exe = "C:\turmo-build\v4\turmo-monitor\target\release\turmo-monitor.exe"
$themes = Join-Path $PSScriptRoot "..\..\themes"
$tmp = Join-Path $env:TEMP "turmo-settings-test"
Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory "$tmp\TURMO" | Out-Null
$env:APPDATA = $tmp
function Set-Turmo($o) { ($o | ConvertTo-Json -Depth 4) | Set-Content "$tmp\TURMO\settings.json" -Encoding utf8 }
$base = @{ theme = "flight-deck"; orientation = "portrait"; refresh_ms = 500; brightness = 100; units = @{ temp = "celsius" } }
Set-Turmo $base
$out = "$tmp\out.txt"; $err = "$tmp\err.txt"
$p = Start-Process -FilePath $exe -ArgumentList "--run", "--themes", $themes, "--seconds", "42" -RedirectStandardOutput $out -RedirectStandardError $err -PassThru -WindowStyle Hidden
"PID $($p.Id)"
$steps = @(
  @(8,  "brightness 30",        @{ brightness = 30 }),
  @(6,  "fahrenheit, 100 %",    @{ brightness = 100; units = @{ temp = "fahrenheit" } }),
  @(6,  "theme zen-garden",     @{ theme = "zen-garden" }),
  @(6,  "landscape",            @{ orientation = "landscape" }),
  @(8,  "portrait, celsius",    @{ orientation = "portrait"; units = @{ temp = "celsius" } })
)
foreach ($s in $steps) {
  Start-Sleep -Seconds $s[0]
  foreach ($k in $s[2].Keys) { $base[$k] = $s[2][$k] }
  Set-Turmo $base
  "$(Get-Date -Format HH:mm:ss) -> $($s[1])"
}
$p.WaitForExit(30000) | Out-Null
"exit code: $($p.ExitCode)"
"--- stdout (without per-frame lines):"
Get-Content $out | Where-Object { $_ -notmatch '^(sample|cpu \d)' }
"--- stderr:"; Get-Content $err
"--- lock left behind: $(Test-Path "$tmp\TURMO\monitor.lock")"
