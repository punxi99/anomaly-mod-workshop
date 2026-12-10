"""Build the launcher's self-contained Windows x64 network client."""
from pathlib import Path
from importlib.metadata import distribution
from zipfile import ZipFile, ZIP_DEFLATED
import hashlib

here = Path(__file__).resolve().parent
runtime = here / "python-3.12.10-embed-amd64.zip"
with runtime.open("rb") as stream:
    assert hashlib.file_digest(stream, "sha256").hexdigest() == "4acbed6dd1c744b0376e3b1cf57ce906f9dc9e95e68824584c8099a63025a3c3"
packages = {"requests":"2.33.0","urllib3":"2.8.0","charset-normalizer":"3.5.2","certifi":"2026.5.20","idna":"3.20"}
with ZipFile(runtime) as official, ZipFile(here / "network.zip","w",ZIP_DEFLATED) as out:
    for name in official.namelist():
        out.writestr(name,official.read(name))
    for name,version in packages.items():
        dist=distribution(name)
        assert dist.version==version
        for file in dist.files:
            rel=file.as_posix()
            if ".." in file.parts or "__pycache__" in file.parts: continue
            if file.suffix in {".py",".pem"} or ".dist-info/" in rel and file.name!="RECORD":
                out.write(file.locate(),rel)
    out.write(here / "download.py","download.py")
