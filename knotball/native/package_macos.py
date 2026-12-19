import os
from pathlib import Path
import platform
import plistlib
import shutil
import subprocess
import tempfile

here = Path(__file__).resolve().parent
target = here.parents[1] / "target" / "knotball-native"
out = here.parents[1] / "output" / "knotball"
app = out / "Knotball.app"
archive = out / f"Knotball-macOS-{platform.machine()}.zip"


def run(*args):
    subprocess.run(args, cwd=here, check=True, env={**os.environ, "CARGO_TARGET_DIR": str(target)})


def package():
    if platform.system() != "Darwin":
        raise SystemExit("Use macOS to build an application bundle.")
    run("cargo", "build", "--locked", "--release")
    out.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target) as staging:
        root = Path(staging)
        bundle = root / app.name
        content = bundle / "Contents"
        resources = content / "Resources"
        resources.mkdir(parents=True)
        (content / "MacOS").mkdir()
        shutil.copy2(target / "release/knotball-native", content / "MacOS/Knotball")
        shutil.copy2(here / "art/OFL.txt", resources)
        info = {
            "CFBundleIdentifier": "com.wrigglingpandas.knotball",
            "CFBundleName": "Knotball",
            "CFBundleDisplayName": "Knotball",
            "CFBundleExecutable": "Knotball",
            "CFBundleIconFile": "Knotball.icns",
            "CFBundlePackageType": "APPL",
            "CFBundleShortVersionString": "0.1.0",
            "CFBundleVersion": "1",
            "NSHighResolutionCapable": True,
            "NSPrincipalClass": "NSApplication",
            "LSApplicationCategoryType": "public.app-category.sports-games",
        }
        (content / "Info.plist").write_bytes(plistlib.dumps(info))
        icons = root / "Knotball.iconset"
        icons.mkdir()
        for logical_size in (16, 32, 128, 256, 512):
            for scale in (1, 2):
                suffix = "@2x" if scale == 2 else ""
                name = f"icon_{logical_size}x{logical_size}{suffix}.png"
                run("sips", "-Z", str(logical_size * scale), here / "art/icon.png", "--out", icons / name)
        run("iconutil", "-c", "icns", icons, "-o", resources / "Knotball.icns")
        run("codesign", "--force", "--sign", "-", bundle)
        run("codesign", "--verify", "--strict", bundle)
        run("ditto", "-c", "-k", "--keepParent", bundle, root / archive.name)
        if app.exists():
            existing = plistlib.loads((app / "Contents/Info.plist").read_bytes())
            if existing.get("CFBundleIdentifier") != info["CFBundleIdentifier"]:
                raise FileExistsError(app)
            app.rename(root / "previous.app")
        bundle.rename(app)
        (root / archive.name).replace(archive)
    print(app)
    print(archive)


if __name__ == "__main__":
    package()
