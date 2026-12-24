"""Build both portable Windows ZIPs from the current app and pinned v7 assets."""
import argparse
import hashlib
import json
import re
from patch.package import build_patch
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parent
APP = "download/Handy_Source/"
VERSION = json.loads((ROOT.parent / "package.json").read_text())["version"]
EXE = ROOT.parent / "src-tauri/target/x86_64-pc-windows-msvc/release/handy.exe"
MODELS = {
    "Data/models/cohere-transcribe-2.0-nano-Q8_0.gguf":
        "2afb16bce03e75f2c25aefc3dbc0eaba8734a98a6ddb3bba50147d6b6fcbcd89",
    "Data/text-models/qwen35-0.8b-muesli-v15-Q8_0.gguf":
        "c663b91db6e9761359bd404d9cf852e8267d28d99fad4f5f8ef8b988d257e462",
}


def digest(path):
    sha = hashlib.sha256()
    with path.open("rb") as src:
        while chunk := src.read(1024 * 1024):
            sha.update(chunk)
    return sha.hexdigest()


def build(runtime, models):
    variant = "Full"
    output = ROOT / f"Handy-{VERSION}-Windows-x64-{variant}.zip"
    temp = output.with_suffix(".tmp")
    with ZipFile(runtime) as source, ZipFile(temp, "w") as archive:
        for name in ("download/README.txt", "download/START.cmd", "Import-Handy.ps1"):
            content = (ROOT / name).read_text(encoding="ascii").replace("\n", "\r\n")
            if name.endswith(".ps1"):
                name = APP + name
            archive.writestr(ZipInfo(name), content, compress_type=ZIP_DEFLATED)
        archive.writestr(ZipInfo(APP + "handy.exe"), EXE.read_bytes(), compress_type=ZIP_DEFLATED)
        for entry in source.namelist():
            name = entry.removeprefix("Handy-v7-Local-Models/")
            if (name.startswith(("resources/", "model-info/qwen35-muesli/"))
                    or name.endswith(".dll") or "LICENSE" in name
                    or name in {"portable", "Data/settings_store.json",
                                "MODEL-README.md", "FORMATTER-MODEL-README.md"}):
                archive.writestr(ZipInfo(APP + name), source.read(entry),
                                 compress_type=ZIP_DEFLATED)
        for folder in ("Data/models/", "Data/text-models/"):
            archive.writestr(ZipInfo(APP + folder), b"")
        for name, path in models.items():
            sha = hashlib.sha256()
            with path.open("rb") as src, archive.open(ZipInfo(APP + name), "w") as dst:
                while chunk := src.read(1024 * 1024):
                    sha.update(chunk)
                    dst.write(chunk)
            if sha.hexdigest() != MODELS[name]:
                raise ValueError(f"Unexpected model contents for {path}")
    with ZipFile(temp) as archive:
        required = {"handy.exe", "portable", "Data/settings_store.json",
                    "resources/formatter/handy_formatter.dll", "Import-Handy.ps1", *models}
        if any(APP + name not in archive.namelist() for name in required) or archive.testzip():
            raise ValueError("Incomplete or corrupt release")
    temp.replace(output)
    print(output, flush=True)
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("runtime", "speech", "cleanup"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    if digest(args.runtime) != "ecb0320a284ab4ab505c537354142449a9240bd7fc8ca8bf3b4c5590b3c811c5":
        parser.error("Expected the original v7 Muesli release ZIP")
    resource = f"ProductVersion\0{VERSION}\0".encode("utf-16le")
    if not re.fullmatch(r"\d+\.\d+\.\d+", VERSION) or resource not in EXE.read_bytes():
        parser.error("Rebuild the Windows executable with the current version first")
    small = ROOT / f"Handy-{VERSION}-Windows-x64-Update.zip"
    build_patch(small)
    print(small, flush=True)
    full = build(args.runtime, dict(zip(MODELS, (args.speech, args.cleanup))))
    (ROOT / "SHA256SUMS.txt").write_text(
        "".join(f"{digest(path)}  {path.name}\n" for path in (small, full)), encoding="ascii"
    )
