# Exercise the actual Update archive in an isolated profile. No GUI or real processes.
param([Parameter(Mandatory)][string]$Zip)
$ErrorActionPreference = 'Stop'
$root = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$profileBefore = $env:USERPROFILE
$patchBefore = $env:HANDY_PATCH
$fromBefore = $env:HANDY_FROM
$modeBefore = $env:HANDY_MODELS_ONLY
$base = Join-Path $root 'Local Projects/Handy'
$target = Join-Path $base 'Handy_Source'
$old = Join-Path $root 'Another [copy]/Handy_Source/Data'
$extra = Join-Path $root 'Downloads/older/Handy_Source/Data'
$snapshot = 'huggingface/hub/models--example--speech/snapshots/0123456789012345678901234567890123456789'
$state = @{ Answers = [Collections.Queue]::new(); Launches = 0; Running = $false }
function Get-Process {
    if ($state.Running) { [pscustomobject]@{ Path = "$base/Handy_Source/handy.exe" } }
}
function Read-Host {
    if (!$state.Answers.Count) { throw 'Unexpected prompt' }
    return $state.Answers.Dequeue()
}
function Start-Process {
    param($FilePath, $WorkingDirectory)
    if ($FilePath -ne (Join-Path $base 'START.cmd') -or $WorkingDirectory -ne $base) { throw 'Wrong launcher' }
    $state.Launches++
    $state.Running = $true
}
function Invoke-Update([string[]]$Answers) {
    $state.Running = $false
    foreach ($answer in $Answers) { $state.Answers.Enqueue($answer) }
    & ([scriptblock]::Create([IO.File]::ReadAllText((Join-Path $env:HANDY_PATCH 'Update.ps1'))))
    if ($state.Answers.Count) { throw 'Unexpected prompts' }
}
try {
    $env:USERPROFILE = $root
    $env:HANDY_PATCH = Join-Path $root 'Downloads/Update'
    $env:HANDY_MODELS_ONLY = '0'
    $env:HANDY_FROM = "$target/Data"
    Expand-Archive -LiteralPath $Zip -DestinationPath $env:HANDY_PATCH
    foreach ($path in @("$target/Data/models","$target/resources/formatter","$old/$snapshot","$old/models","$old/text-models","$extra/models")) {
        [void][IO.Directory]::CreateDirectory($path)
    }
    foreach ($path in @('handy.exe','portable','resources/formatter/handy_formatter.dll','Data/settings_store.json','Data/models/keep.gguf')) {
        [IO.File]::WriteAllText("$target/$path", 'original')
    }
    $launcher = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'download/START.cmd')) -replace '\r?\n',"`r`n"
    [IO.File]::WriteAllText("$base/START.cmd", $launcher)
    [IO.File]::WriteAllText("$old/$snapshot/cached.gguf", 'cached')
    [IO.File]::WriteAllText("$old/$snapshot/unfinished.gguf.partial", 'ignore')
    [IO.File]::WriteAllText("$old/models/keep.gguf", 'ignore')
    [IO.File]::WriteAllText("$old/models/legacy.bin", 'legacy')
    [IO.File]::WriteAllText("$old/text-models/other.gguf", 'ignore')
    [IO.File]::WriteAllText("$extra/models/other.gguf", 'other')
    Invoke-Update @('Y')
    $expected = (Get-FileHash -LiteralPath "$env:HANDY_PATCH/handy.exe").Hash
    if ((Get-FileHash -LiteralPath "$target/handy.exe").Hash -ne $expected) { throw 'Wrong executable' }
    $env:HANDY_FROM = ''
    Invoke-Update @('M','A','Y')
    foreach ($path in @("$snapshot/cached.gguf",'models/legacy.bin','models/other.gguf')) {
        if (![IO.File]::Exists("$target/Data/$path")) { throw "Missing $path" }
    }
    if ([IO.File]::Exists("$target/Data/$snapshot/unfinished.gguf.partial") -or
        [IO.File]::Exists("$target/Data/text-models/other.gguf")) { throw 'Unexpected file' }
    Invoke-Update @('R','Y')
    foreach ($path in @('handy.exe','Data/settings_store.json','Data/models/keep.gguf')) {
        if ([IO.File]::ReadAllText("$target/$path") -ne 'original') { throw "Unexpected change to $path" }
    }
    if ($state.Launches -ne 3) { throw 'Expected three launches' }
    if (@(Get-ChildItem -LiteralPath $target -Filter '*.bak').Count -ne 2) { throw 'Backup count' }
    Write-Host 'Update, speech recovery and rollback passed.'
} finally {
    $env:USERPROFILE = $profileBefore
    $env:HANDY_PATCH = $patchBefore
    $env:HANDY_FROM = $fromBefore
    $env:HANDY_MODELS_ONLY = $modeBefore
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force }
}
