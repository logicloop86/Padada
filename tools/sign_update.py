#!/usr/bin/env python3
"""给 updates/latest.json 追加 ed25519 签名。

签名对象是去除 signature 后的规范 JSON（字段顺序 version, pub_date,
notes, assets；紧凑分隔符；UTF-8 不转义），必须与 Rust
`padada_core::update::canonical_manifest_bytes` 一致。

用法：
    python tools/sign_update.py updates/latest.json <private-key.pem>
"""
import base64
import json
import subprocess
import sys
import tempfile
from pathlib import Path


def canonical_bytes(data: dict) -> bytes:
    """与 Rust ManifestPayload/BTreeMap 一致的规范字节。

    顶层字段顺序固定；assets 必须按 key 排序（Rust 是 BTreeMap），
    不能依赖 JSON 文件里的书写顺序，否则双平台清单验签会失败。
    """
    payload = {
        "version": data["version"],
        "pub_date": data.get("pub_date", ""),
        "notes": data.get("notes", ""),
        "assets": {k: data["assets"][k] for k in sorted(data["assets"])},
    }
    return json.dumps(
        payload, ensure_ascii=False, separators=(",", ":")
    ).encode("utf-8")


def main() -> None:
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    manifest_path = Path(sys.argv[1])
    key_path = Path(sys.argv[2])
    if not key_path.is_file():
        raise SystemExit(f"找不到私钥：{key_path}（必须离线保存，不能提交仓库）")
    data = json.loads(manifest_path.read_text(encoding="utf-8-sig"))
    canonical = canonical_bytes(data)
    with tempfile.NamedTemporaryFile(delete=False) as f:
        f.write(canonical)
        tmp = f.name
    try:
        sig = subprocess.check_output(
            [
                "openssl",
                "pkeyutl",
                "-sign",
                "-inkey",
                str(key_path),
                "-rawin",
                "-in",
                tmp,
            ]
        )
    finally:
        Path(tmp).unlink(missing_ok=True)
    data["signature"] = base64.b64encode(sig).decode("ascii")
    manifest_path.write_text(
        json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(f"signed {manifest_path} ({len(sig)} bytes signature)")


if __name__ == "__main__":
    main()
