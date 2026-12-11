"""Build the b73 channel from the exported host ZIP and the pinned catalog."""
import argparse
import hashlib
import gzip
import json
import re
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
CHANNEL = HERE / "b73"


def digest(data):
    return hashlib.sha256(data).hexdigest()


def group_hash(files):
    return digest("".join(path + "\0" + (sha or "-") + "\n"
                          for path, sha in sorted(files.items())).encode())


def encode(obj):
    return (json.dumps(obj, ensure_ascii=False, indent=2) + "\n").encode()


def build(tag):
    if not re.fullmatch(r"v\d{1,5}\.\d{1,5}\.\d{1,5}", tag):
        raise ValueError("Invalid version tag")
    packed = (HERE.parent / "pack.gz").read_bytes()
    catalog = json.loads(gzip.decompress(packed))
    catalog_id = digest(packed)[:12].upper()
    archive = CHANNEL / "RayLink-b73-update.zip"
    blobs = CHANNEL / "files"
    blobs.mkdir(exist_ok=True)
    with zipfile.ZipFile(archive) as src:
        manifest = json.loads(src.read("manifest.json").decode("utf-8-sig"))
        if manifest["catalog"] != catalog_id or manifest["format"] != "raylink-b73-v2":
            raise ValueError("Incompatible host ZIP")
        groups = {name: {} for name in manifest["mods"]}
        owners = {}
        for f in catalog["files"]:
            if f["mod"] in groups:
                groups[f["mod"]][f["path"]] = f["sha"]
                owners[f["path"]] = f["mod"]
        groups["host"] = {}
        overrides = []
        for f in sorted(manifest["files"], key=lambda item: item["path"]):
            path, sha = f["path"], f["after"]
            size = 0
            if sha is not None:
                payload = src.read("gamedata/" + path)
                size = len(payload)
                if digest(payload) != sha:
                    raise ValueError("Invalid checksum for " + path)
                (blobs / sha).write_bytes(payload)
            groups[owners.get(path, "host")][path] = sha
            overrides.append(dict(path=path, sha=sha, size=size))
    index = encode(dict(format=1, catalog=catalog_id,
                        groups={k: group_hash(v) for k, v in sorted(groups.items())},
                        overrides=overrides))
    (CHANNEL / "index.json").write_bytes(index)
    (CHANNEL / "channel.json").write_bytes(encode(dict(
        tag=tag, catalog=catalog_id, sha256=digest(archive.read_bytes()),
        bytes=archive.stat().st_size, indexSha256=digest(index), indexBytes=len(index))))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("tag")
    build(parser.parse_args().tag)
