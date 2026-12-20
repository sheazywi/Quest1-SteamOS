"""Make streamsim's stationary Main10 chart and both references in a new directory."""
from pathlib import Path
import re
import struct
import subprocess
import sys


def bounds():
    source = Path(__file__).with_name("headset-dev").joinpath("streamsim.cpp").read_text()
    data = source.split("const uint32_t INSET[2][4] =")[1].split(";")[0]
    for eye, row in enumerate(re.findall(r"{([^{}]+)}", data)):
        x, y, u, v = [struct.unpack(">f", bytes.fromhex(h))[0]
                      for h in re.findall(r"0x([0-9a-f]{8})", row)]
        top = 1024 + eye * 2048
        yield x * 1024, y * 4096 - top, u * 1024, v * 4096 - top


def chart(eye):
    from PIL import Image, ImageDraw
    im = Image.new("RGB", (1024, 1024), "#808080")
    d = ImageDraw.Draw(im)
    for n in range(1, 9):
        x = 120 * n - 40
        for i in range(104):
            c = "white" if i // n % 2 else "black"
            d.line((x+i, 120, x+i, 280), c)
            d.line((x, 300+i, x+103, 300+i), c)
            d.line((x+i, 810, x+i, 885), "red" if i // n % 2 else "cyan")
    d.rectangle((80, 430, 499, 650), "#202020")
    d.polygon([(280, 430), (499, 430), (499, 650), (300, 650)], "#e0e0e0")
    d.polygon([(530, 520), (960, 560), (960, 650), (530, 650)], "#aaaaaa")
    for i in range(1024):
        g = i // 4
        d.line((i, 700, i, 740), (g, g, g))
        d.line((i, 741, i, 790), (g, 255-g, 128))
    for i in range(10):
        d.ellipse((100*i, 930, 100*i+18, 948), outline="white")
        d.text((100*i+21, 930), "Steam 72 Hz", fill="white")
    d.rectangle((0, 0, 1023, 1023), outline=("orange", "blue")[eye], width=8)
    return im


def atlas():
    from PIL import Image, ImageDraw
    out = Image.new("RGB", (1024, 4096))
    for eye, box in enumerate(bounds()):
        inset = chart(eye)
        # Render the same scene in wide coordinates with subpixel crop registration.
        x, y, u, v = box
        wide = inset.transform((4096, 4096), Image.Transform.AFFINE,
                               (256/(u-x), 0, -1024*x/(u-x), 0, 256/(v-y), -1024*y/(v-y)),
                               fillcolor="#303030").resize(inset.size, Image.Resampling.BOX)
        wide.paste(inset.resize((224, 224)), (4 if eye == 0 else 796, 400))
        for index, image in enumerate((inset, wide)):
            d = ImageDraw.Draw(image)
            d.rectangle((20, 20, 160, 58), ("green", "purple")[index])
            d.text((25, 30), "LR"[eye] + (" inset", " wide")[index])
            out.paste(image, (0, 2048*eye + index*1024))
    return out


if __name__ == "__main__":
    dest = Path(sys.argv[1])
    dest.mkdir()
    atlas().save(dest / "original.png")
    ff = ["ffmpeg", "-loglevel", "error"]
    subprocess.run(ff + ["-loop", "1", "-framerate", "72", "-i", "original.png", "-frames:v", "72",
                         "-pix_fmt", "yuv420p10le", "-c:v", "libx265", "-preset", "fast", "-profile:v", "main10",
                         "-x265-params", "pools=4:bframes=0:keyint=72:repeat-headers=1:log-level=error",
                         "-crf", "16", "-f", "hevc", "stream.265"], cwd=dest, check=True)
    subprocess.run(ff + ["-i", "stream.265", "-frames:v", "1", "decoded.png"], cwd=dest, check=True)


def bar_response(row, width, *, antialias=False, cubic=False):
    """Model one horizontal slice of streamsim's inset, averaged over 16 warp phases.

    Return residual variation on unresolved single-pixel bars, then contrast
    on 2, 3, 4, 6 and 8 pixel bars. Exclude the edges of each group.
    """
    from statistics import mean, pstdev

    def linear(samples, x):
        x = min(max(x, 0), len(samples) - 1)
        i = int(x)
        return samples[i] + (x - i) * (samples[min(i + 1, len(samples) - 1)] - samples[i])

    offset = (1024 / 535 - 1) / 2 if width != 1024 else 0
    if antialias and width != 1024:
        offset = .5
    centers = ((i + .5) * 1024 / width - .5 for i in range(width))
    tile = [(linear(row, x - offset) + linear(row, x + offset)) / 2 for x in centers]
    result = []
    for n in (1, 2, 3, 4, 6, 8):
        start = n * 120 - 40
        phases = []
        for phase in range(16):
            black, white = [], []
            for i in range(590):
                x = (i + phase / 16 + .5) * 1024 / 590
                if start + 5 < x < start + 99:
                    group = white if int((x - start) // n) % 2 else black
                    y = x * width / 1024 - .5
                    if cubic:
                        f = y - int(y)
                        y += .65 * f * (1-f) * (2*f-1)
                    group.append(linear(tile, y))
            phases.append(pstdev(black + white) if n == 1 else mean(white) - mean(black))
        result.append(mean(phases))
    return result
