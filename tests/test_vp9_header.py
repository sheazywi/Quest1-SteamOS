"""The VA driver reads a VP9 frame's show_frame and refresh_frame_flags from its uncompressed header."""
import subprocess
import sys
from pathlib import Path

import pytest


def test_vp9_header(root, build_native):
    if not sys.platform.startswith("linux"):
        pytest.skip("host build of a Linux driver function")
    src = (Path(root) / "src/vaapi/quest1_drv_video.c").read_text()
    start = src.index("static bool vp9_header")
    end = src.index("//! A frame venus decoded without showing it")
    exe = build_native("#include <stdint.h>\n#include <stdbool.h>\n#include <stddef.h>\n#include <stdio.h>\n"
                       + src[start:end] + PROBE, lang="c", flags=[])
    subprocess.run([exe], check=True, timeout=10)


PROBE = r"""
#include <assert.h>
int main(void)
{
    bool show = false;
    uint8_t refresh = 0;
    uint8_t key[] = {0x82, 0x49, 0x83, 0x42};          /* key frame, shown */
    assert(vp9_header(key, sizeof key, &show, &refresh) && show && refresh == 0xff);
    uint8_t hidden[] = {0x84, 0x00, 0x80};             /* inter frame, hidden, refreshes slot 2 */
    assert(vp9_header(hidden, sizeof hidden, &show, &refresh) && !show && refresh == 0x04);
    uint8_t existing[] = {0x88};                       /* show_existing_frame: not a frame to decode */
    assert(!vp9_header(existing, sizeof existing, &show, &refresh));
    assert(!vp9_header(hidden, 1, &show, &refresh));   /* too short */
    return 0;
}
"""
