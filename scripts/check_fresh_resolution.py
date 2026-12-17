"""从无锁文件消费者解析依赖，检查问题包及其声明的最低 Rust 版本。"""
import json
import pathlib
import subprocess
import sys
import tempfile
import tomllib

root = pathlib.Path(__file__).resolve().parents[1]
manifest = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
msrv = manifest["workspace"]["package"]["rust-version"]
msrv_parts = tuple(map(int, msrv.split(".")[:2]))

with tempfile.TemporaryDirectory(prefix="easyofd-consumer-") as directory:
    project = pathlib.Path(directory)
    (project / "src").mkdir()
    (project / "src/lib.rs").write_text("pub fn smoke() {}\n")
    (project / "Cargo.toml").write_text(
        '[package]\nname = "easyofd-dependency-consumer"\nversion = "0.0.0"\n'
        f'edition = "2024"\nrust-version = "{msrv}"\n'
        '[workspace]\nresolver = "3"\n[dependencies]\neasyofd = { path = '
        + json.dumps(str(root / "crates/easyofd")) + ' }\n'
    )
    command = ["cargo", "metadata", "--manifest-path", str(project / "Cargo.toml"),
               "--format-version", "1"]
    metadata = json.loads(subprocess.check_output(command))
    subprocess.run([sys.executable, str(root / "scripts/check_dependency_contract.py"),
                    str(project / "Cargo.lock")], check=True)
    incompatible = []
    for package in metadata["packages"]:
        version = package.get("rust_version")
        if version and tuple(map(int, version.split(".")[:2])) > msrv_parts:
            incompatible.append(f'{package["name"]}@{package["version"]}: Rust {version}')
    if incompatible:
        raise SystemExit("\n".join(incompatible))
    print(f"Fresh consumer graph: no banned dependencies; declared MSRV <= Rust {msrv}")
