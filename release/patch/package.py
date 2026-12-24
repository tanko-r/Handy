"""Build the in-place Windows update or the optional speech recovery utility."""
from hashlib import sha256
from pathlib import Path
import sys
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parent
EXE = ROOT.parents[1] / "src-tauri/target/x86_64-pc-windows-msvc/release/handy.exe"


def build_patch(output, repair=False):
    exe = None if repair else EXE.read_bytes()
    temp = output.with_suffix(".tmp")
    files = [ROOT / "START.cmd", ROOT / "Update.ps1", ROOT.parent / "Import-Handy.ps1"]
    if not repair:
        files.append(ROOT / "README.txt")
    with ZipFile(temp, "w") as archive:
        for path in files:
            text = path.read_text(encoding="ascii")
            if repair and path.name == "START.cmd":
                text = text.replace("HANDY_MODELS_ONLY=0", "HANDY_MODELS_ONLY=1")
            archive.writestr(ZipInfo(path.name), text.replace("\n", "\r\n"), ZIP_DEFLATED)
        if exe:
            archive.writestr(ZipInfo("SHA256.txt"), sha256(exe).hexdigest())
            archive.writestr(ZipInfo("handy.exe"), exe, ZIP_DEFLATED)
    with ZipFile(temp) as archive:
        if archive.testzip() or (not repair and archive.read("handy.exe") != exe):
            raise ValueError("Incomplete or corrupt update")
    temp.replace(output)


if __name__ == "__main__":
    build_patch(Path(sys.argv[1]), repair="--repair" in sys.argv[2:])
