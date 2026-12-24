param(
    [Parameter(Mandatory)][string]$Destination,
    [string]$Source,
    [ValidateSet('Upgrade', 'Models', 'Inventory', 'Speech')][string]$Mode = 'Models',
    [string[]]$Include
)
$ErrorActionPreference = 'Stop'
function Get-SpeechFiles([string]$data) {
    $direct = Join-Path $data 'models'
    if ((Split-Path -Leaf $data) -eq 'models') { $direct = $data }
    if ([IO.Directory]::Exists($direct)) {
        foreach ($f in Get-ChildItem -LiteralPath $direct -File) {
            if ($f.Extension -in '.gguf','.bin' -and $f.Length -gt 0 -and !$f.Name.StartsWith('.')) {
                [pscustomobject]@{File=$f; Relative="models/$($f.Name)"}
            }
        }
    }
    # Preserve repository and revision so Handy recognizes catalog IDs. Copy
    # the actual snapshot contents, not duplicate blobs or temporary downloads.
    $hub = Join-Path $data 'huggingface/hub'
    if (![IO.Directory]::Exists($hub)) { return }
    foreach ($repo in Get-ChildItem -LiteralPath $hub -Directory -Filter 'models--*') {
        $snapshots = Join-Path $repo.FullName 'snapshots'
        if (![IO.Directory]::Exists($snapshots)) { continue }
        foreach ($rev in Get-ChildItem -LiteralPath $snapshots -Directory) {
            foreach ($f in Get-ChildItem -LiteralPath $rev.FullName -File -Filter '*.gguf') {
                if ($f.Name.StartsWith('.') -or ![IO.File]::Exists($f.FullName)) { continue }
                if (!$f.Length -and !($f.Attributes -band [IO.FileAttributes]::ReparsePoint)) { continue }
                $rel = "huggingface/hub/$($repo.Name)/snapshots/$($rev.Name)/$($f.Name)"
                [pscustomobject]@{File=$f; Relative=$rel}
            }
        }
    }
}
if ($Mode -eq 'Inventory') { Get-SpeechFiles $Source; return }
if (Get-Process -Name handy -ErrorAction SilentlyContinue) {
    throw 'Quit Handy from the system tray before copying files.'
}
if (!$Source) {
    $Source = Read-Host 'Paste the path to your old download, Handy_Source or Data folder (or one GGUF for models only)'
}
$Source = $Source.Trim().Trim('"')
if (!$Source) { throw 'No folder selected.' }
$sourceDir = Get-Item -LiteralPath $Source
$dest = (Get-Item -LiteralPath $Destination).FullName
$upgrade = $Mode -eq 'Upgrade'
$single = !$sourceDir.PSIsContainer
if ($single) {
    if ($Mode -ne 'Models' -or $sourceDir.Extension -ne '.gguf') { throw 'Choose an old Handy folder or a GGUF model.' }
    $relativeModel = switch ($sourceDir.Name) {
        'Handy-v7-Cohere-Transcribe-2-Nano-Q8_0.gguf' { 'models/cohere-transcribe-2.0-nano-Q8_0.gguf' }
        'Handy-v7-Qwen-Muesli-0.8B-Q8_0.gguf' { 'text-models/qwen35-0.8b-muesli-v15-Q8_0.gguf' }
        'Handy-v7-LFM3-Muesli-1.7B-Q4_K_M.gguf' { 'text-models/lfm3-1.7b-muesli-v15-Q4_K_M.gguf' }
        default {
            $kind = Read-Host 'S for speech or T for text cleanup'
            if ($kind -eq 'S') { "models/$($sourceDir.Name)" }
            elseif ($kind -eq 'T') { "text-models/$($sourceDir.Name)" }
            else { throw 'No model type selected.' }
        }
    }
} else {
    foreach ($relative in 'download/Handy_Source/Data', 'Handy_Source/Data', 'Data') {
        $candidate = Join-Path $sourceDir.FullName $relative
        if (Test-Path -LiteralPath $candidate -PathType Container) {
            $sourceDir = Get-Item -LiteralPath $candidate
            break
        }
    }
    $old = $sourceDir.FullName
    if ($old -eq $dest) { throw 'Choose your previous installation, not this one.' }
}
$settings = Join-Path $dest 'settings_store.json'
if ($upgrade) {
    if (!(Test-Path -LiteralPath (Join-Path $old 'settings_store.json') -PathType Leaf)) {
        throw 'No settings found. Choose the previous Handy Data folder.'
    }
    if ((Test-Path -LiteralPath (Join-Path $dest '.ready')) -or
        (Get-ChildItem -LiteralPath $dest -Filter 'history.db*' -Force) -or
        (Test-Path -LiteralPath (Join-Path $dest 'recordings')) -or
        (Get-FileHash -LiteralPath $settings).Hash -ne 'aa01ea5dfc08360cc87390ddcb31d382423477193e863cfcb3944c07b2fe4ac1') {
        throw 'Upgrade requires a freshly extracted copy. Existing data was left alone.'
    }
    $null = Get-Content -LiteralPath (Join-Path $old 'settings_store.json') -Raw -Encoding UTF8 | ConvertFrom-Json
}

# Stage only missing files. Ignore executables and incomplete downloads.
$stage = Join-Path $dest ([guid]::NewGuid().ToString())
$pending = @{}
function Stage-File($file, $relative) {
    $target = Join-Path $dest $relative
    if (Test-Path -LiteralPath $target) { return }
    $temp = Join-Path $stage ([guid]::NewGuid().ToString())
    [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($temp)) | Out-Null
    Write-Host "Copying $relative ..."
    [IO.File]::Copy($file.FullName, $temp)
    if ($Mode -eq 'Speech') {
        if ((Get-FileHash -LiteralPath $file.FullName -Algorithm SHA256).Hash -ne
            (Get-FileHash -LiteralPath $temp -Algorithm SHA256).Hash) { throw "Verification failed for $relative" }
    }
    $pending[$target] = $temp
}

[IO.Directory]::CreateDirectory($stage) | Out-Null
try {
    if ($single) {
        Stage-File $sourceDir $relativeModel
    } else {
        $found = 0
        foreach ($entry in Get-SpeechFiles $old) {
            if ($Include -and $entry.Relative -notin $Include) { continue }
            $found++
            Stage-File $entry.File $entry.Relative
        }
        if ($Mode -ne 'Speech') {
            $folder = 'text-models'
            $dir = Join-Path $old $folder
            if ($sourceDir.Name -eq $folder) { $dir = $old }
            if (Test-Path -LiteralPath $dir -PathType Container) {
                foreach ($file in Get-ChildItem -LiteralPath $dir -File -Filter '*.gguf') {
                    $found++
                    Stage-File $file "$folder/$($file.Name)"
                }
            }
        }
        if (!$upgrade -and !$found) {
            throw 'No model files found. Select Data or a folder named models or text-models.'
        }
    }
    if ($upgrade) {
        foreach ($name in 'history.db', 'history.db-wal', 'history.db-shm', 'history.db-journal') {
            $path = Join-Path $old $name
            if (Test-Path -LiteralPath $path -PathType Leaf) {
                Stage-File (Get-Item -LiteralPath $path) $name
            }
        }
        $audio = Join-Path $old 'recordings'
        if (Test-Path -LiteralPath $audio -PathType Container) {
            foreach ($file in Get-ChildItem -LiteralPath $audio -File -Filter '*.wav') {
                Stage-File $file "recordings/$($file.Name)"
            }
        }
        $newSettings = Join-Path $stage 'settings_store.json'
        [IO.File]::Copy((Join-Path $old 'settings_store.json'), $newSettings)
    }
    foreach ($target in $pending.Keys) {
        [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($target)) | Out-Null
        [IO.File]::Move($pending[$target], $target)
    }
    if ($upgrade) {
        [IO.File]::Replace($newSettings, $settings, (Join-Path $stage 'defaults.json'))
    }
    Write-Host "Import complete. Copied $($pending.Count) missing files. Existing models were kept."
} finally {
    Remove-Item -LiteralPath $stage -Recurse -Force
}
