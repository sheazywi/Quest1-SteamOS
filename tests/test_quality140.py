import subprocess
from pathlib import Path

import pytest

from tools.quality140 import atlas, bounds


def test_simulator_geometry():
    boxes = list(bounds())
    assert len(boxes) == 2
    for x, y, u, v in boxes:
        assert 0 < x < u < 1024 and 0 < y < v < 1024
        assert (int((u-x)*1.5), int((v-y)*1.5)) == (589, 535)


def test_chart_registration():
    pytest.importorskip("PIL")
    image = atlas()
    assert image.size == (1024, 4096)
    for eye, (x, y, u, v) in enumerate(bounds()):
        for col, value in [(180, 32), (420, 224)]:
            assert image.getpixel((col, eye*2048+540))[0] == value
            point = round(x+col*(u-x)/1024), eye*2048+1024+round(y+540*(v-y)/1024)
            assert image.getpixel(point)[0] == value


def test_reference_patch_applies():
    subprocess.run(["git", "apply", "--check", "tools/headset-dev/full-inset.patch"],
                   cwd=Path(__file__).resolve().parents[1], check=True)


@pytest.mark.parametrize("reference", [False, True])
def test_inset_coordinates(tmp_path, reference):
    """Exercise the actual helper used by both consumers, without Vulkan."""
    import shutil
    cc = shutil.which("cc")
    if not cc:
        pytest.skip("needs a C compiler")
    root = Path(__file__).resolve().parents[1]
    src = Path("src/vklayer-steamvr/quest1_modifier_copy.c")
    (tmp_path / src.parent).mkdir(parents=True)
    shutil.copy(root / src, tmp_path / src)
    if reference:
        subprocess.run(["git", "apply", "--include=" + str(src),
                    root / "tools/headset-dev/full-inset.patch"], cwd=tmp_path, check=True)
    code = (tmp_path / src).read_text()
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
    struct q1_views v = {2, {{0,.25,1,.5},{0,.75,1,1}},
                            {{.4,.33,.78,.42},{.22,.83,.6,.92}}};
    int32_t tile[2][4];
    float view[2][4];
    assert(qcp_tiles(&v, 1024, 4096, tile, view));
    if (!REFERENCE) {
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
    } else for (int i=0; i<2; ++i) {
        assert(tile[i][0]==0 && tile[i][1]==2048*i);
        assert(tile[i][2]==1024 && tile[i][3]==1024);
    }
    v.eyes = 1;
    assert(!qcp_tiles(&v, 1024, 4096, tile, view));
}
"""
    subprocess.run([cc, f"-DREFERENCE={int(reference)}", "-x", "c", "-", "-o", "probe"], input=probe,
                   text=True, cwd=tmp_path, check=True)
    subprocess.run([tmp_path / "probe"], check=True)


def test_filtered_tile_preserves_bars_without_full_resolution_aliasing():
    pytest.importorskip("PIL")
    from tools.quality140 import bar_response, chart
    row = list(chart(0).convert("L").crop((0, 200, 1024, 201)).tobytes())
    old, filtered, full = (bar_response(row, w) for w in (589, 768, 1024))
    assert filtered[0] < old[0] < full[0]
    assert all(new > base for new, base in zip(filtered[1:], old[1:]))


def test_vary_inset_patch_applies():
    subprocess.run(["git", "apply", "--check", "tools/headset-dev/vary-inset.patch"],
                   cwd=Path(__file__).resolve().parents[1], check=True)


def test_alias_rejection_at_fractional_phases():
    pytest.importorskip("PIL")
    from tools.quality140 import bar_response, chart
    row = chart(0).convert("L").crop((0, 200, 1024, 201)).tobytes()
    old = bar_response(row, 768)
    for cubic in (False, True):
        current = bar_response(row, 960, antialias=True, cubic=cubic)
        assert current[0] < old[0] * .05
        assert all(a > b for a, b in zip(current[1:], old[1:]))
