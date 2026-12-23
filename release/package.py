"""Package the pinned v7 runtime and its two default local models."""
import argparse
import hashlib
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

ROOT = Path(__file__).resolve().parent
APP = "download/Handy_Source/"
MODELS = {
    "Data/models/cohere-transcribe-2.0-nano-Q8_0.gguf":
        "2afb16bce03e75f2c25aefc3dbc0eaba8734a98a6ddb3bba50147d6b6fcbcd89",
    "Data/text-models/qwen35-0.8b-muesli-v15-Q8_0.gguf":
        "c663b91db6e9761359bd404d9cf852e8267d28d99fad4f5f8ef8b988d257e462",
}


def build(runtime, speech, cleanup):
    output = ROOT / "Handy-Windows-x64.zip"
    temp = output.with_suffix(".tmp")
    if hashlib.sha256(runtime.read_bytes()).hexdigest() != (
        "ecb0320a284ab4ab505c537354142449a9240bd7fc8ca8bf3b4c5590b3c811c5"
    ):
        raise ValueError("Expected the original v7 Muesli release ZIP")
    with ZipFile(runtime) as source, ZipFile(temp, "w") as archive:
        for name in ("download/README.txt", "download/START-HANDY.cmd"):
            content = (ROOT / name).read_text(encoding="ascii").replace("\n", "\r\n")
            archive.writestr(ZipInfo(name), content, compress_type=ZIP_DEFLATED)
        for entry in source.namelist():
            name = entry.removeprefix("Handy-v7-Local-Models/")
            if (name.startswith(("resources/", "model-info/qwen35-muesli/"))
                    or name.endswith(".dll") or "LICENSE" in name
                    or name in {"handy.exe", "portable", "Data/settings_store.json",
                                "MODEL-README.md", "FORMATTER-MODEL-README.md"}):
                archive.writestr(ZipInfo(APP + name), source.read(entry),
                                 compress_type=ZIP_DEFLATED)
        for (name, expected), path in zip(MODELS.items(), (speech, cleanup)):
            digest = hashlib.sha256()
            with path.open("rb") as src, archive.open(ZipInfo(APP + name), "w") as dst:
                while chunk := src.read(1024 * 1024):
                    digest.update(chunk)
                    dst.write(chunk)
            if digest.hexdigest() != expected:
                raise ValueError(f"Unexpected model contents for {path}")
    with ZipFile(temp) as archive:
        required = {"handy.exe", "portable", "Data/settings_store.json",
                    "resources/formatter/handy_formatter.dll", *MODELS}
        if any(APP + name not in archive.namelist() for name in required) or archive.testzip():
            raise ValueError("Incomplete or corrupt release")
    temp.replace(output)
    print(output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("runtime", "speech", "cleanup"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    build(args.runtime, args.speech, args.cleanup)
