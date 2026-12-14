# Real-world check of the USB link: another program holds COM4 for 8 s, the Monitor must say "busy",
# then connect by itself; a second Monitor must be refused; the status file and lock must exist, then go.
$exe = "C:\turmo-build\v4\turmo-monitor\target\release\turmo-monitor.exe"
$themes = Join-Path $PSScriptRoot "..\..\themes"
$dir = Join-Path $env:APPDATA "TURMO"
$out = "C:\turmo-build\v4\link_test.out"
$sp = New-Object System.IO.Ports.SerialPort "COM4", 115200
$sp.Open()
$p = Start-Process -FilePath $exe -ArgumentList "--run", "--theme", "flight-deck", "--landscape", "--themes", $themes, "--seconds", "22" -RedirectStandardOutput $out -PassThru -WindowStyle Hidden
Start-Sleep -Seconds 4
"--- status while COM4 is held:"; Get-Content (Join-Path $dir "monitor_status.json")
"--- lock:"; Get-Content (Join-Path $dir "monitor.lock"); "(monitor pid $($p.Id))"
"--- second instance:"; & $exe --run --theme flight-deck --landscape --themes $themes --seconds 3; "exit code $LASTEXITCODE"
Start-Sleep -Seconds 3
$sp.Close(); $sp.Dispose(); "--- COM4 released"
Start-Sleep -Seconds 8
"--- status after release:"; Get-Content (Join-Path $dir "monitor_status.json")
$p.WaitForExit(30000) | Out-Null
"--- monitor output:"; Get-Content $out
"--- after exit: lock exists = $(Test-Path (Join-Path $dir 'monitor.lock')), status exists = $(Test-Path (Join-Path $dir 'monitor_status.json'))"

