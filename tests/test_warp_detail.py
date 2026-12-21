"""Check the shaders embedded in Monado's actual build patch and their GLSL sources."""
from pathlib import Path
import re
import shutil
import struct
import subprocess

import pytest

ROOT = Path(__file__).resolve().parents[1] / "src/monado"


@pytest.mark.parametrize("name", ["warp_frag", "warp_frag1", "warp_frag_sharp", "warp_hudc_frag", "compose_frag"])
def test_warp_shader(name, tmp_path):
    path = f"src/xrt/compositor/main/quest1_{name.split('_')[0]}_spv.h"
    header = (ROOT / path).read_text()
    patch = (ROOT / "quest1-monado.patch").read_text()
    part = patch.split(f"+++ b/{path}\n", 1)[1].split("diff --git ", 1)[0]
    assert "".join(line[1:] for line in part.splitlines(True) if line.startswith("+")) == header
    before, words = header.split("static const uint32_t q1_" + name + "_spv[] = {")
    words = re.findall(r"0x[0-9a-f]+", words.split("};")[0])
    binary = tmp_path / "embedded.spv"
    binary.write_bytes(b"".join(struct.pack("<I", int(w, 16)) for w in words))
    code = before[before.rindex("// #version"):].split("static const")[0]
    source = tmp_path / "shader.frag"
    source.write_text("\n".join(line[3:] for line in code.splitlines()) + "\n")
    if name.startswith("warp"):
        assert "texture(src," in code
    else:
        keyed = code.split("if (KEYED) {")[1].split("const bool trivial")[1]
        assert "picture(" not in keyed
    if shutil.which("spirv-val"):
        subprocess.run(["spirv-val", "--target-env", "vulkan1.0", binary], check=True)
    if shutil.which("glslangValidator"):
        subprocess.run(["glslangValidator", "-V", "-Os", source, "-o", tmp_path / "new.spv"], check=True)


def test_no_phase_remap_in_warp():
    """2026-12-20: the cubic phase remap sharpened every texel of the picture, so the wide
    periphery (the PC's picture magnified, already sharpened by its CAS) looked bold.
    Plain hardware filtering only: no sharp_uv remap in either shader."""
    headers = ROOT / "src/xrt/compositor/main"
    for shader in ("compose", "warp"):
        code = (headers / f"quest1_{shader}_spv.h").read_text()
        assert "sharp_uv" not in code and "0.65 * f" not in code
    assert "sharp_uv" not in (ROOT / "quest1-monado.patch").read_text()
