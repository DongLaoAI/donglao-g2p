"""Build hook: compile the C core, its dictionary and (when `cargo` exists) the Rust core into the wheel.

Everything has a Python fallback, so a toolchain is optional: `DONGLAOG2P_PURE=1`, a non-Linux platform or no C compiler give a
pure-Python wheel (`py3-none-any`); otherwise the wheel is tagged for the platform and carries `_native_build/`.
"""
import os
import shutil
import sys
from pathlib import Path

from setuptools import setup
from setuptools.command.build_py import build_py
from setuptools.dist import Distribution

try:
    from wheel.bdist_wheel import bdist_wheel
except ImportError:  # pragma: no cover
    bdist_wheel = None

ROOT = Path(__file__).resolve().parent


def wants_native() -> bool:
    return not os.environ.get("DONGLAOG2P_PURE") and sys.platform.startswith("linux") and shutil.which(os.environ.get("CC", "cc")) is not None


class BinaryDistribution(Distribution):
    def has_ext_modules(self) -> bool:
        return wants_native()


class BuildPy(build_py):
    def run(self) -> None:
        super().run()
        if not wants_native():
            return
        sys.path.insert(0, str(ROOT / "src"))
        from donglaog2p import native

        out = Path(self.build_lib) / "donglaog2p" / native.BUILD_DIR.name
        native.build(out, compiler=os.environ.get("CC", "cc"), rust=True)


cmdclass = {"build_py": BuildPy}
if bdist_wheel is not None:

    class BdistWheel(bdist_wheel):
        def get_tag(self):
            _, _, platform = super().get_tag()
            return ("py3", "none", platform) if wants_native() else ("py3", "none", "any")

    cmdclass["bdist_wheel"] = BdistWheel

setup(cmdclass=cmdclass, distclass=BinaryDistribution)
