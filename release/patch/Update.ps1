$ErrorActionPreference = 'Stop'
$modelsOnly = $env:HANDY_MODELS_ONLY -eq '1'
if (!$modelsOnly) {
    $source = Join-Path $env:HANDY_PATCH 'handy.exe'
    $expected = (Get-Content -LiteralPath (Join-Path $env:HANDY_PATCH 'SHA256.txt') -Raw).Trim()
    if ((Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash -ne $expected) {
        throw 'The downloaded program did not match its checksum. Please extract the ZIP again.'
    }
}
$patchDir = [IO.Path]::GetFullPath($env:HANDY_PATCH).TrimEnd([char[]]'\/')
$downloads = @(Join-Path $env:USERPROFILE 'Downloads')
try {
    $shellFolders = Get-ItemProperty -LiteralPath 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\User Shell Folders'
    $redirect = $shellFolders.'{374DE290-123F-4565-9164-39C4925E467B}'
    if ($redirect) { $downloads += [Environment]::ExpandEnvironmentVariables($redirect) }
} catch {}
function Test-Download([string]$path) {
    foreach ($root in $downloads) {
        $prefix = $root.TrimEnd([char[]]'\/') + [IO.Path]::DirectorySeparatorChar
        if ($path -eq $root -or $path.StartsWith($prefix, [StringComparison]::OrdinalIgnoreCase)) { return $true }
    }
    return $false
}
function Test-Portable([string]$folder) {
    if (!$folder -or $folder -eq $patchDir -or (Test-Download $folder)) { return $false }
    foreach ($part in @('portable','handy.exe','resources/formatter/handy_formatter.dll')) {
        if (![IO.File]::Exists([IO.Path]::Combine($folder,$part))) { return $false }
    }
    return [IO.Directory]::Exists([IO.Path]::Combine($folder,'Data'))
}
function Resolve-Handy([string]$value) {
    if (!$value) { return }
    $value = [Environment]::ExpandEnvironmentVariables($value.Trim().Trim('"').Trim("'"))
    $item = Get-Item -LiteralPath $value -Force -ErrorAction SilentlyContinue
    if (!$item) { return }
    if (!$item.PSIsContainer) {
        if ($item.Name -ne 'handy.exe') { return }
        $item = $item.Directory
    }
    if ($item.Name -eq 'Data') { $item = $item.Parent }
    if (!$item) { return }
    if (Test-Portable $item.FullName) { return $item.FullName }
    $found = @()
    foreach ($child in @('Handy_Source','download/Handy_Source')) {
        $candidate = [IO.Path]::GetFullPath([IO.Path]::Combine($item.FullName,$child))
        if (Test-Portable $candidate) { $found += $candidate }
    }
    if ($found.Count -eq 1) { return $found[0] }
}
function Find-Handy([switch]$ModelSources) {
    if ($ModelSources) { Write-Host 'Looking for speech models in other Handy Data folders, including Downloads...' }
    else { Write-Host 'Looking for portable Handy installations in your profile, excluding Downloads...' }
    $pending = New-Object 'System.Collections.Generic.Stack[System.IO.DirectoryInfo]'
    $pending.Push([IO.DirectoryInfo]::new($env:USERPROFILE))
    $skip = @($downloads + $patchDir)
    while ($pending.Count) {
        $dir = $pending.Pop()
        if ($ModelSources) {
            if ($dir.Name -eq 'Data' -and ($dir.Parent.Name -eq 'Handy_Source' -or
                [IO.File]::Exists([IO.Path]::Combine($dir.FullName,'settings_store.json')))) {
                $dir.FullName
                continue
            }
        } elseif ($skip -contains $dir.FullName) { continue }
        if (!$ModelSources -and [IO.File]::Exists([IO.Path]::Combine($dir.FullName,'handy.exe')) -and (Test-Portable $dir.FullName)) {
            $dir.FullName
        }
        try {
            foreach ($child in $dir.EnumerateDirectories()) {
                if (!($child.Attributes -band [IO.FileAttributes]::ReparsePoint)) { $pending.Push($child) }
            }
        } catch [UnauthorizedAccessException] { continue }
          catch [IO.IOException] { continue }
          catch [System.Security.SecurityException] { continue }
    }
}
function Wait-HandyExit {
    if (Get-Process -Name handy -ErrorAction SilentlyContinue) {
        Write-Host 'Quit Handy from its tray menu. This window will continue automatically.' -ForegroundColor Yellow
        while (Get-Process -Name handy -ErrorAction SilentlyContinue) { Start-Sleep -Milliseconds 500 }
    }
}
function Repair-Speech([string]$destination) {
    $import = [scriptblock]::Create([IO.File]::ReadAllText((Join-Path $env:HANDY_PATCH 'Import-Handy.ps1')))
    $present = @(& $import -Mode Inventory -Source $destination -Destination $destination)
    Write-Host "Speech files currently in $destination" -ForegroundColor Cyan
    if (!$present.Count) { Write-Host 'No local speech models found.' }
    foreach ($entry in $present) { Write-Host "  $($entry.Relative)" }
    $sources = @(Find-Handy -ModelSources | Sort-Object -Unique)
    while ($true) {
        $missing = @()
        $seen = @{}
        foreach ($data in $sources) {
            if ($data -eq $destination) { continue }
            try { $files = @(& $import -Mode Inventory -Source $data -Destination $destination) }
            catch { Write-Host "Could not read $data"; continue }
            foreach ($entry in $files) {
                $relative = $entry.Relative
                if ($seen.ContainsKey($relative) -or (Test-Path -LiteralPath (Join-Path $destination $relative))) { continue }
                $seen[$relative] = $true
                $missing += [pscustomobject]@{Data=$data; Relative=$relative; File=$entry.File}
            }
        }
        if ($missing.Count) {
            Write-Host 'Available to copy' -ForegroundColor Cyan
            for ($i = 0; $i -lt $missing.Count; $i++) {
                $m = $missing[$i]
                Write-Host ("[{0}] {1} ({2:N1} MiB) from {3}" -f ($i+1),$m.File.Name,($m.File.Length/1MB),$m.Data)
            }
        } else { Write-Host 'No missing speech files found in other Handy copies.' }
        $answer = Read-Host 'Choose numbers (e.g. 1,3), A for all, P for another Data path, or Enter to cancel'
        if (!$answer) { return $false }
        if ($answer -eq 'P') {
            $path = (Read-Host 'Paste your old Data folder path').Trim().Trim('"').Trim("'")
            if (!$path) { continue }
            $path = [Environment]::ExpandEnvironmentVariables($path)
            if (Test-Path -LiteralPath $path -PathType Container) {
                $sources = @((Get-Item -LiteralPath $path).FullName)
            } else { Write-Host 'Folder not found.' }
            continue
        }
        if (!$missing.Count) { continue }
        if ($answer -eq 'A') { $selected = $missing }
        else {
            $selected = @()
            foreach ($part in ($answer -split ',' | Sort-Object -Unique)) {
                $number = 0
                if (![int]::TryParse($part,[ref]$number) -or $number -lt 1 -or $number -gt $missing.Count) {
                    $selected = @()
                    break
                }
                $selected += $missing[$number-1]
            }
            if (!$selected.Count) { Write-Host 'Choose a listed number.'; continue }
        }
        Write-Host "Copy $($selected.Count) missing speech files into $destination"
        if ((Read-Host 'Continue? [Y/N]') -ne 'Y') { return $false }
        Wait-HandyExit
        foreach ($group in ($selected | Group-Object Data)) {
            & $import -Mode Speech -Source $group.Name -Destination $destination -Include @($group.Group.Relative)
        }
        foreach ($entry in $selected) {
            if (![IO.File]::Exists((Join-Path $destination $entry.Relative))) { throw "Missing after import: $($entry.Relative)" }
        }
        Write-Host 'Speech model recovery complete.' -ForegroundColor Green
        return $true
    }
}
$repair = $false
$folder = $null
$paths = @()
if ($env:HANDY_FROM) {
    $folder = Resolve-Handy $env:HANDY_FROM
    if (!$folder) { Write-Host 'That path did not identify a portable installation outside Downloads.' }
} else {
    $paths = @(Get-Process -Name handy -ErrorAction SilentlyContinue | ForEach-Object {
        if ($_.Path) { Resolve-Handy $_.Path }
    } | Sort-Object -Unique)
    if ($paths.Count -eq 0) { $paths = @(Find-Handy | Sort-Object -Unique) }
    if ($paths.Count -eq 1) { $folder = $paths[0] }
}
$restore = $null
while ($true) {
    if (!$folder) {
        for ($i = 0; $i -lt $paths.Count; $i++) { Write-Host "[$($i+1)] $($paths[$i])" }
        $answer = Read-Host 'Choose a number, paste the Data or Handy folder path, or press Enter to cancel'
        if (!$answer) { return }
        $index = 0
        if ([int]::TryParse($answer,[ref]$index) -and $index -gt 0 -and $index -le $paths.Count) {
            $folder = $paths[$index-1]
        } else { $folder = Resolve-Handy $answer }
        if (!$folder) { Write-Host 'Choose an existing portable Handy folder outside Downloads.'; continue }
    }
    $target = Join-Path $folder 'handy.exe'
    $last = Get-ChildItem -LiteralPath $folder -Filter 'handy-before-*.exe.bak' -File |
        Where-Object { !($_.Attributes -band [IO.FileAttributes]::ReparsePoint) } |
        Sort-Object Name -Descending | Select-Object -First 1
    Write-Host "Target: $target" -ForegroundColor Cyan
    Write-Host "Data:   $(Join-Path $folder 'Data')"
    if ($modelsOnly) {
        $answer = Read-Host '[Y] Find missing speech models  [S] Search profile  [P] Paste path  [Enter] Cancel'
        if ($answer -eq 'Y') { $answer = 'M' }
    } else {
        Write-Host 'A timestamped backup is saved beside handy.exe when replacing it.'
        if ($last) { Write-Host "[R] Restore $($last.Name)" }
        $answer = Read-Host '[Y] Update  [M] Recover speech models  [S] Search profile  [P] Paste path  [Enter] Cancel'
    }
    if ($answer -eq 'M') {
        if (!(Repair-Speech (Join-Path $folder 'Data'))) { return }
        $repair = $true
        break
    }
    if (!$answer) { return }
    if ($answer -eq 'S') { $paths = @(Find-Handy | Sort-Object -Unique); $folder = $null; continue }
    if ($answer -eq 'P') { $paths = @(); $folder = $null; continue }
    if (!$modelsOnly -and $answer -eq 'R' -and $last) {
        if ((Read-Host "Restore $($last.Name) to $target? [Y/N]") -ne 'Y') { continue }
        $restore = $last.FullName
        break
    }
    if ($answer -eq 'Y') { break }
    $folder = Resolve-Handy $answer
    if (!$folder) { Write-Host 'Unrecognized input. Choose a portable copy outside Downloads.' }
}
if (!$repair) {
    if ($restore) {
        $source = $restore
        $expected = (Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash
    }
    Wait-HandyExit
    if (!(Test-Portable $folder)) { throw 'The installation changed. Run START.cmd again.' }
    if ((Get-Item -LiteralPath $target).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Choose a regular Handy executable.' }
    if ((Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash -ne $expected) {
        $backup = Join-Path $folder ('handy-before-' + (Get-Date -Format 'yyyyMMdd-HHmmss-fff') + '.exe.bak')
        $temp = Join-Path $folder ([guid]::NewGuid().ToString() + '.tmp')
        try {
            [IO.File]::Copy($source,$temp)
            if ((Get-FileHash -LiteralPath $temp -Algorithm SHA256).Hash -ne $expected) { throw 'Copy failed.' }
            $previous = (Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash
            [IO.File]::Replace($temp,$target,$backup)
            if ((Get-FileHash -LiteralPath $backup -Algorithm SHA256).Hash -ne $previous) {
                throw "Backup verification failed. Check $backup before launching."
            }
            Write-Host "Backup saved to $backup"
        } finally {
            if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp }
        }
    }
    if ((Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash -ne $expected) {
        throw "Installed program verification failed. Check $target."
    }
    Write-Host "Installed and verified: $target" -ForegroundColor Green
}

# Only launch known portable scripts whose relative Handy_Source is this target.
$known = @(
    'eded02189a5b979b37b542240260945668ae14deb8d4d049b4ae1b4ea46753f7',
    '13a140ef94313ab24fbc86597eac7cd4260b5beee0467c1e5f08d99859ddc91d',
    '70383c0119eb6721d7c0119bc6b249d149379fcc7337cb12c71c2c7718f03d8d'
)
$launcher = $null
$parent = Split-Path -Parent $folder
if ((Split-Path -Leaf $folder) -eq 'Handy_Source') {
    foreach ($name in @('START.cmd','START-HANDY.cmd')) {
        $candidate = Join-Path $parent $name
        if ((Test-Path -LiteralPath $candidate -PathType Leaf) -and
            ($known -contains (Get-FileHash -LiteralPath $candidate -Algorithm SHA256).Hash)) {
            $launcher = $candidate
            break
        }
    }
}
if ($launcher) {
    Write-Host "Opening $launcher"
    try {
        Start-Process -FilePath $launcher -WorkingDirectory $parent
        for ($attempt = 0; $attempt -lt 16; $attempt++) {
            Start-Sleep -Milliseconds 250
            if (Get-Process -Name handy -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $target }) {
                Write-Host 'Handy is running.' -ForegroundColor Green
                return
            }
        }
        Write-Host 'The launcher opened, but Handy has not been confirmed running yet.'
    } catch {
        Write-Host "Windows did not open the launcher. $($_.Exception.Message)" -ForegroundColor Yellow
    }
} else {
    Write-Host 'No matching standard Handy launcher found.'
}
Write-Host "Use your usual Handy launcher in $parent."
[void](Read-Host 'Press Enter to close')
