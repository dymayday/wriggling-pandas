from pathlib import Path
import base64
import os
import shutil
import subprocess

here = Path(__file__).resolve().parent
target = here.parent / "target" / "knotball"
dest = here.parent / "output" / "knotball"
env = {**os.environ, "CARGO_TARGET_DIR":str(target), "RUSTFLAGS":'--cfg getrandom_backend="unsupported"'}
if shutil.which("rustup"):
    env["RUSTC"] = subprocess.check_output(["rustup", "which", "--toolchain", "stable", "rustc"], text=True).strip()
subprocess.run(["cargo", "build", "--target", "wasm32-unknown-unknown", "--locked", "--release"], cwd=here, env=env, check=True)
binary = (target / "wasm32-unknown-unknown/release/knotball.wasm").read_bytes()
page = (here/"index.html").read_text().replace("{{GAME}}", (here/"court.js").read_text())
page = page.replace("{{WASM}}", base64.b64encode(binary).decode())
dest.mkdir(parents=True, exist_ok=True)
(target / "inline.html").write_text(page.replace("{{STANDALONE}}", ""))
style = "body{background:#07111b;padding:clamp(4px,2vw,22px)}"
(dest / "Knotball.html").write_text(page.replace("{{STANDALONE}}",style))
print(dest/"Knotball.html")
