#!/usr/bin/env python3
"""Light sanity checks that run without a Rust/Android toolchain.

- All Android XML resources are well-formed.
- The web UI's <script> block parses as JavaScript (via `node --check`).
- The Rust sources contain no stray non-UTF8 / obvious placeholder text.
"""
import pathlib
import re
import subprocess
import sys
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parent.parent
failures = []


def check(condition: bool, message: str) -> None:
    status = "ok" if condition else "FAIL"
    print(f"[{status}] {message}")
    if not condition:
        failures.append(message)


# 1. Android XML -----------------------------------------------------------
xml_files = sorted((ROOT / "app/src/main").rglob("*.xml"))
for path in xml_files:
    try:
        ET.parse(path)
        check(True, f"XML well-formed: {path.relative_to(ROOT)}")
    except ET.ParseError as e:
        check(False, f"XML broken: {path.relative_to(ROOT)}: {e}")

# 2. Web UI JavaScript -----------------------------------------------------
html = ROOT / "rust/src/web/index.html"
text = html.read_text(encoding="utf-8")
scripts = re.findall(r"<script>(.*?)</script>", text, flags=re.S)
check(len(scripts) == 1, "web/index.html has exactly one inline <script> block")
if scripts:
    js = ROOT / "scripts/_extracted_web.js"
    js.write_text(scripts[0], encoding="utf-8")
    try:
        proc = subprocess.run(
            ["node", "--check", str(js)], capture_output=True, text=True, timeout=60
        )
        check(proc.returncode == 0, "web UI JavaScript syntax"
              + (f": {proc.stderr.strip()[:300]}" if proc.returncode else ""))
    except FileNotFoundError:
        print("[skip] node not available — JS syntax check skipped")

# 3. Rust sources ----------------------------------------------------------
rs_files = sorted((ROOT / "rust/src").rglob("*.rs"))
check(len(rs_files) >= 10, f"rust sources present ({len(rs_files)} files)")
for path in rs_files:
    data = path.read_bytes()
    try:
        data.decode("utf-8")
        ok = True
    except UnicodeDecodeError:
        ok = False
    check(ok, f"UTF-8: {path.relative_to(ROOT)}")
    content = data.decode("utf-8", errors="replace")
    check("TODO" not in content and "unimplemented!()" not in content,
          f"no placeholders: {path.relative_to(ROOT)}")

# 4. JNI symbol names match Kotlin declarations ----------------------------
# Every `external fun` in NativeBridge must have a matching exported symbol
# in rust/src/jni.rs (catches renames of the JNI contract).
kotlin = (ROOT / "app/src/main/java/com/oustery/terract/bridge/NativeBridge.kt").read_text()
rust_jni = (ROOT / "rust/src/jni.rs").read_text()
methods = re.findall(r"external fun (\w+)", kotlin)
check(len(methods) >= 4, f"Kotlin declares JNI methods ({len(methods)} found)")
for method in methods:
    check(f"Java_com_oustery_terract_bridge_NativeBridge_{method}" in rust_jni,
          f"Rust exports JNI symbol for {method}")

# 5. Gradle wrapper present -------------------------------------------------
for p in ("gradlew", "gradle/wrapper/gradle-wrapper.jar", "gradle/wrapper/gradle-wrapper.properties"):
    check((ROOT / p).exists(), f"gradle wrapper file: {p}")

print()
if failures:
    print(f"{len(failures)} check(s) FAILED")
    sys.exit(1)
print("All checks passed.")
