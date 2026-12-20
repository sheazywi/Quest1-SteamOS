"""Exercise the layer's actual inset geometry and row packing without a GPU."""
from pathlib import Path
import subprocess

import pytest


def test_filtered_inset_packing(tmp_path):
    import shutil
    cc = shutil.which("cc")
    if not cc:
        pytest.skip("needs a C compiler")
    root = Path(__file__).resolve().parents[1]
    src = Path("src/vklayer-steamvr/quest1_modifier_copy.c")
    code = (root / src).read_text()
    start = code.index("static bool qcp_tile_layout(")
    wrapper = code.index("static bool qcp_tiles(", start)
    helper = code[start:code.index("\n}", wrapper)+2]
    record = (root / src.with_name("quest1_modifier_record.c")).read_text()
    helper += record[record.index("struct qmc_pack\n{"):record.index("static bool qmc_pack_get(")]
    probe = """
#include <stdbool.h>
#include <stdint.h>
#include <assert.h>
#include <stddef.h>
#include <string.h>
enum { QCP_EDGE = 2 };
struct q1_views { int eyes; float wide[2][4], inset[2][4]; };
""" + helper + """
int main(void) {
    assert(qcp_tap_offset(1024,4096,1)==0);
    assert(qcp_tap_offset(1024,4096,1.25f)==.25f);
    assert(qcp_tap_offset(1024,4096,1024.f/535)==.5f);
    assert(qcp_tap_offset(1024,4096,2.5f)==.625f);
    assert(qcp_tap_offset(832,3328,1.5f)==.25f);
    struct q1_views v = {2, {{0,.25,1,.5},{0,.75,1,1}},
                            {{.4,.33,.78,.42},{.22,.83,.6,.92}}};
    int32_t tile[2][4];
    float view[2][4];
    assert(qcp_tiles(&v, 1024, 4096, tile, view));
    {
        int32_t footprint[2][2];
        assert(qcp_tile_layout(&v,1024,4096,tile,view,footprint));
        assert(footprint[0][0]==583 && footprint[0][1]==552);
        assert(tile[0][1]==4 && tile[1][1]==2052);
        assert(tile[0][2]==960 && tile[0][3]==960);
        struct qmc_pack pk;
        qmc_pack_make(&pk,1024,4096,true,tile,view);
        assert(pk.h==4096 && pk.n==1);
        v.inset[0][3] += .02f;
        assert(qcp_tile_layout(&v,1024,4096,tile,view,footprint));
        assert(tile[0][3]==960 && footprint[0][1]>552);
        assert(qmc_pack_fits(&pk,1024,4096,true,tile,view));
        assert(!qmc_pack_fits(&pk,832,3328,true,tile,view));
        v.inset[0][3] += .03f;
        assert(qcp_tiles(&v,1024,4096,tile,view));
        assert(qmc_pack_fits(&pk,1024,4096,true,tile,view));
        assert(tile[0][3]>=960 && tile[0][3]<=1016);
        assert(qcp_tiles(&v,832,3328,tile,view));
        assert(tile[0][2]<768);
        qmc_pack_make(&pk,832,3328,true,tile,view);
        assert(pk.h<3328 && qmc_pack_fits(&pk,832,3328,true,tile,view));
        for (int first=0;first<=1;first++) {
            assert(qcp_tiles(&v,1024,4096,tile,view));
            qmc_pack_make(&pk,1024,4096,first,tile,view);
            for (int i=1;i<250;i++) {
                v.inset[0][1]=.25f;
                v.inset[0][3]=.25f+i*.001f;
                assert(qcp_tiles(&v,1024,4096,tile,view));
                assert(qmc_pack_fits(&pk,1024,4096,true,tile,view));
                assert(qmc_pack_fits(&pk,1024,4096,false,NULL,NULL));
                assert(qmc_pack_dy(&pk,tile[0][1])==0);
            }
        }
    }
    v.eyes = 1;
    assert(!qcp_tiles(&v, 1024, 4096, tile, view));
}
"""
    subprocess.run([cc, "-x", "c", "-", "-o", "probe"], input=probe,
                   text=True, cwd=tmp_path, check=True)
    subprocess.run([tmp_path / "probe"], check=True)


def test_nearest_reconstruction(tmp_path):
    """Separable three-tap row equals two linear reads at +/- half a pixel."""
    import math
    import re
    import shutil
    import struct

    def linear(values, x):
        i = math.floor(x)
        t = x-i
        return values[max(0, i)]*(1-t) + values[min(len(values)-1, i+1)]*t

    for values in ([0, 1, 0, 1, 0], [.2, .7, .9, .8, .4]):
        for i, middle in enumerate(values):
            for phase in range(32):
                f = phase/32
                left, right = values[max(0, i-1)], values[min(len(values)-1, i+1)]
                result = (middle + left*(1-f) + right*f)*.5
                assert result == pytest.approx((linear(values, i+f-1)+linear(values, i+f))*.5)
                if 0 < i < 4 and middle in (0, 1):
                    assert result == .5

    root = Path(__file__).resolve().parents[1] / "src/vklayer-steamvr"
    shader = root / "nv12_down.frag"
    assert "mid + mix(left, right, f)" in shader.read_text()
    header = (root / "quest1_nv12_spv.h").read_text().split("nv12_down_frag[] = {")[1]
    binary = tmp_path / "down.spv"
    binary.write_bytes(b"".join(struct.pack("<I", int(x, 16)) for x in re.findall("0x[0-9a-f]+", header)))
    if shutil.which("spirv-val"):
        subprocess.run(["spirv-val", "--target-env", "vulkan1.0", binary], check=True)
    if shutil.which("glslangValidator"):
        subprocess.run(["glslangValidator", "-V", shader, "-o", tmp_path / "compiled.spv"], check=True)
