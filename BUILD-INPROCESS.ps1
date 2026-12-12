# Run on a Windows development machine with Rust, Bun, CMake and MSVC C++ tools.
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $vad = Join-Path $PSScriptRoot 'src-tauri/resources/models/silero-vad-v6.2-F32.gguf'
    if (-not (Test-Path $vad)) {
        New-Item -ItemType Directory -Force (Split-Path $vad) | Out-Null
        Invoke-WebRequest 'https://huggingface.co/handy-computer/silero-vad-v6.2-gguf/resolve/main/silero-vad-v6.2-F32.gguf' -OutFile $vad
    }
    if ((Get-FileHash $vad -Algorithm SHA256).Hash.ToLowerInvariant() -ne '0d871a800c420fdd5d1b17a3aea4296d1c39608f0ff4a9295eb76457eb1c88e6') {
        throw 'Silero VAD resource checksum mismatch'
    }
    & bun install --frozen-lockfile
    if ($LASTEXITCODE -ne 0) { throw 'Dependency installation failed' }
    & bun run build
    if ($LASTEXITCODE -ne 0) { throw 'Frontend build failed' }
    & cargo build --manifest-path src-tauri/Cargo.toml --release --bin handy --features custom-protocol --locked
    if ($LASTEXITCODE -ne 0) { throw 'Windows build failed' }
    Write-Host 'Built src-tauri/target/release/handy.exe (in-process CPU inference).'
    Write-Host 'Package it with resources/, portable marker, and the matching VC runtime DLLs.'
} finally {
    Pop-Location
}
