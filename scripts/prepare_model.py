"""Prepare pinned, local-only MiniLM assets. Standard library only; never run by the app."""
import argparse
import hashlib
import io
from pathlib import Path
import tarfile
from urllib.request import urlopen
from zipfile import ZipFile

MODEL = ("https://registry.npmjs.org/@ryanstark24/sfgraph-models/-/sfgraph-models-1.9.1.tgz", "d3f0062345461fe46ea25681af5bf3856600e04ffeffaa95a86f14e3e40e5014")
RUNTIME = {
    "windows": ("https://files.pythonhosted.org/packages/5d/54/7139d463bb0a312890c9a5db87d7815d4a8cce9e6f5f28d04f0b55fcb160/onnxruntime-1.22.1-cp312-cp312-win_amd64.whl", "6a64291d57ea966a245f749eb970f4fa05a64d26672e05a83fdb5db6b7d62f87", "onnxruntime.dll"),
    "linux": ("https://files.pythonhosted.org/packages/0a/50/519828a5292a6ccd8d5cd6d2f72c6b36ea528a2ef68eca69647732539ffa/onnxruntime-1.22.1-cp312-cp312-manylinux_2_27_x86_64.manylinux_2_28_x86_64.whl", "2d39a530aff1ec8d02e365f35e503193991417788641b184f5b1e8c9a6d5ce8d", "libonnxruntime.so.1.22.1"),
}


def fetch(url, checksum):
    with urlopen(url, timeout=90) as response:
        data = response.read()
    if hashlib.sha256(data).hexdigest() != checksum:
        raise ValueError(f"Unexpected SHA-256 for {url}")
    return io.BytesIO(data)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--platform", choices=RUNTIME, default="windows")
    parser.add_argument("--output", type=Path, default=Path(__file__).resolve().parents[1] / "src-tauri/semantic")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    base = "package/data/Xenova/all-MiniLM-L6-v2/"
    with tarfile.open(fileobj=fetch(*MODEL), mode="r:gz") as model:
        for src, dst in [(base+"onnx/model_quantized.onnx", "model.onnx"), (base+"tokenizer.json", "tokenizer.json"), ("package/NOTICE", "MODEL-NOTICE"), ("package/THIRD_PARTY_LICENSES/all-MiniLM-L6-v2/LICENSE", "MODEL-LICENSE")]:
            (args.output/dst).write_bytes(model.extractfile(src).read())
    url, checksum, library = RUNTIME[args.platform]
    with ZipFile(fetch(url, checksum)) as runtime:
        for src, dst in [("capi/"+library, library), ("LICENSE", "ORT-LICENSE"), ("ThirdPartyNotices.txt", "ORT-NOTICES.txt")]:
            (args.output/dst).write_bytes(runtime.read("onnxruntime/"+src))


if __name__ == "__main__":
    main()
