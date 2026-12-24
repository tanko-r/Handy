# Run against a freshly built Full ZIP. No real user data is used.
param([Parameter(Mandatory)][string]$Zip)
$ErrorActionPreference = 'Stop'
$root = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
$old = Join-Path $root "Old user's [copy]/Handy_Source/Data"
$new = Join-Path $root 'download/Handy_Source/Data'
$script = Join-Path $root 'download/Handy_Source/Import-Handy.ps1'
function Check($ok, $message) { if (!$ok) { throw $message } }
try {
    Expand-Archive -LiteralPath $Zip -DestinationPath $root
    foreach ($folder in 'models', 'text-models', 'recordings') {
        [IO.Directory]::CreateDirectory((Join-Path $old $folder)) | Out-Null
    }
    $snapshot = 'huggingface/hub/models--example--speech/snapshots/0123456789012345678901234567890123456789'
    [IO.Directory]::CreateDirectory((Join-Path $old $snapshot)) | Out-Null
    [IO.File]::WriteAllText((Join-Path $old "$snapshot/unfinished.gguf.partial"), 'skip')
    $files = @{
        'settings_store.json' = '{"settings":{"test":true}}'
        'history.db' = 'history'
        'history.db-wal' = 'wal'
        'history.db-shm' = 'shm'
        'recordings/a.wav' = 'audio'
        'models/speech.gguf' = 'speech'
        'models/legacy.bin' = 'legacy'
        "$snapshot/cached.gguf" = 'cached'
        'text-models/cleanup.gguf' = 'cleanup'
    }
    foreach ($key in $files.Keys) { [IO.File]::WriteAllText((Join-Path $old $key), $files[$key]) }
    [IO.File]::WriteAllText((Join-Path $old 'models/unwanted.exe'), 'skip')
    $factory = (Get-FileHash -LiteralPath (Join-Path $new 'settings_store.json')).Hash
    & $script -Mode Models -Source (Join-Path $old 'models') -Destination $new
    Check ((Get-FileHash -LiteralPath (Join-Path $new 'settings_store.json')).Hash -eq $factory) 'settings changed'
    Check (!(Test-Path -LiteralPath (Join-Path $new 'history.db'))) 'history copied'
    Check (!(Test-Path -LiteralPath (Join-Path $new 'models/unwanted.exe'))) 'unexpected file'
    Check ([IO.File]::ReadAllText((Join-Path $new 'models/speech.gguf')) -eq 'speech') 'missing speech'
    & $script -Mode Upgrade -Source (Join-Path $root "Old user's [copy]") -Destination $new
    foreach ($key in $files.Keys) {
        Check ([IO.File]::ReadAllText((Join-Path $new $key)) -eq $files[$key]) "missing $key"
        Check ([IO.File]::ReadAllText((Join-Path $old $key)) -eq $files[$key]) "modified source $key"
    }
    Check (!(Test-Path -LiteralPath (Join-Path $new "$snapshot/unfinished.gguf.partial"))) 'copied partial'
    [IO.File]::WriteAllText((Join-Path $new 'models/speech.gguf'), 'keep')
    & $script -Mode Models -Source $old -Destination $new
    Check ([IO.File]::ReadAllText((Join-Path $new 'models/speech.gguf')) -eq 'keep') 'overwrote model'
    try { & $script -Mode Upgrade -Source $old -Destination $new; throw 'overwrote data' }
    catch { if ($_ -notlike '*freshly extracted*') { throw } }
    $model = Join-Path $root 'Handy-v7-Qwen-Muesli-0.8B-Q8_0.gguf'
    [IO.File]::WriteAllText($model, 'test')
    & $script -Mode Models -Source $model -Destination $new
    Check (Test-Path -LiteralPath (Join-Path $new 'text-models/qwen35-0.8b-muesli-v15-Q8_0.gguf')) 'wrong model name'
    Write-Host 'Import tests passed.'
} finally {
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force }
}
