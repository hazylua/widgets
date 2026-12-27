$ErrorActionPreference = 'Stop'
if (-not $env:CI) { throw 'This would replace the Brown noise on this PC, so it only runs on GitHub' }
Set-Location (Split-Path (Split-Path $PSScriptRoot -Parent) -Parent)

$setup = (Get-Item 'target\package\brown-noise-*-installer.exe').FullName
$packed = (Get-Item 'target\package\brown-noise-*-portable').FullName
$app = "$env:LOCALAPPDATA\Programs\Brown noise"
$program = "$app\brown-noise.exe"
$settings = "$env:APPDATA\brown-noise-widget"
$startMenu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Brown noise.lnk"
$desktop = "$([Environment]::GetFolderPath('Desktop'))\Brown noise.lnk"
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

function Assert-That($name, $condition) {
    if (-not $condition) { throw "Wrong: $name" }
    Write-Output "ok: $name"
}

function Invoke-Silently($file, [string[]]$options = @()) {
    $process = Start-Process $file (@('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART') + $options) -PassThru
    if (-not $process.WaitForExit(120000)) { throw "$file is still running after two minutes" }
    $process.ExitCode
}

function Get-StartCommand { (Get-ItemProperty $runKey).'brown-noise-widget' }

Assert-That 'installs' ((Invoke-Silently $setup '/TASKS=desktop') -eq 0)
foreach ($file in Get-ChildItem $packed -Recurse -File -Exclude portable.txt) {
    $installed = $file.FullName.Replace($packed, $app)
    if ((Get-FileHash $file.FullName).Hash -ne (Get-FileHash $installed).Hash) { throw "$installed differs" }
}
Assert-That 'has every file of the portable version' $true
Assert-That 'isn''t portable' (-not (Test-Path "$app\portable.txt"))
Assert-That 'is in the Start menu and on the desktop' ((Test-Path $startMenu) -and (Test-Path $desktop))

$quit = Start-Process $program '--quit' -Wait -PassThru
Assert-That 'the installed program runs' ($quit.ExitCode -eq 0)
Assert-That 'keeps its settings in AppData' (Test-Path $settings)

$portable = Start-Process "$packed\brown-noise.exe" '--quit' -Wait -PassThru
Assert-That 'the portable version runs' ($portable.ExitCode -eq 0)
Assert-That 'keeps its settings beside itself' (Test-Path "$packed\data")

Remove-Item "$packed\data" -Recurse
Set-Content "$packed\README.txt" 'an older version'
$inside = "`"/DIR=$packed`"", '/PORTABLE=yes', '"/START=--quit"'
Assert-That 'updates the portable version' ((Invoke-Silently $setup $inside) -eq 0)
Assert-That 'replaced its files' ((Get-FileHash "$packed\README.txt").Hash -eq (Get-FileHash "$app\README.txt").Hash)
Assert-That 'stays portable' ((Test-Path "$packed\portable.txt") -and -not (Test-Path "$packed\unins000.exe"))
foreach ($try in 1..20) { if (-not (Test-Path "$packed\data\running.lock")) { Start-Sleep -Milliseconds 500 } }
Assert-That 'opens it again' (Test-Path "$packed\data\running.lock")

$lock = [IO.File]::Open("$settings\running.lock", 'Open', 'ReadWrite', 'ReadWrite')
$lock.Lock(0, [long]::MaxValue)
Assert-That 'refuses to update while it runs' ((Invoke-Silently $setup) -ne 0)
$lock.Close()
Assert-That 'updates' ((Invoke-Silently $setup) -eq 0)

Set-ItemProperty $runKey 'brown-noise-widget' "`"$program`" --at-login"
Set-Content "$settings\settings.toml" 'volume = 0.3'
Assert-That 'uninstalls' ((Invoke-Silently "$app\unins000.exe") -eq 0)
foreach ($try in 1..20) { if (Test-Path $app) { Start-Sleep -Milliseconds 500 } }
Assert-That 'removed the program and the settings' (-not (Test-Path $app) -and -not (Test-Path $settings))
Assert-That 'removed the shortcuts' (-not (Test-Path $startMenu) -and -not (Test-Path $desktop))
Assert-That 'no longer starts at login' (-not (Get-StartCommand))
