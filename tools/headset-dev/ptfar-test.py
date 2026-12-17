"""Emit a standalone ARM64 C++ test comparing the working tree with an older ptprovider.cpp.

git show 8c58d82:src/camtap/ptprovider.cpp > /tmp/before.cpp
python3 tools/headset-dev/ptfar-test.py /tmp/before.cpp > /tmp/ptfar.cpp
g++ -O2 -std=c++17 /tmp/ptfar.cpp -o /tmp/ptfar && timeout 60 /tmp/ptfar
Uses generated data only. Run on native ARM64 for meaningful timings.
Pass band to time the full-resolution overlap or edge to force both cameras in the far test.
"""
from pathlib import Path
import sys

print(r"""
#include <algorithm>
#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <vector>
#include <arm_neon.h>
constexpr int kW = 640, kH = 480;
#define Q1_INLINE __attribute__((always_inline))
""")
for name, path in [("old", Path(sys.argv[1])), ("current", Path(__file__).resolve().parents[2] / "src/camtap/ptprovider.cpp")]:
    code = path.read_text(encoding="utf8")
    print("namespace " + name + " {")
    begin = code.index("static const uint32_t kGrayBase")
    print(code[begin:code.index("\n}", code.index("static inline int Sample(", begin)) + 2])
    print(code[code.index("struct DynFrame\n"):code.index("//! One eye's composite image")])
    print(r"""
void render(const uint8_t *b, const uint8_t *t, int tg, int gain, const float *lat,
            const uint8_t *lut, uint32_t *out, int width, int chunk, double *stats)
{
    DynTables tables;
    if (stats) {
        const uint8_t weights[] = {32, 64, 32};
        for (int i = 0; i < width; i++) {
            int off = (i % (kH - 1)) * kW + i % (kW - 1);
            tables.ownB.Push(i % 7 ? off : DynTables::kNoTap, weights);
            tables.ownT.Push(i % 5 ? off : DynTables::kNoTap, weights);
            tables.ownShare.push_back(i * 37 % 256);
            tables.wOwn.push_back(i * 97 % 256);
        }
    }
    DynFrame df;
    df.bottom = b;
    df.top = t;
    df.gain = gain;
    df.topGain = tg;
    df.lat = lat;
    for (int y = 0; y < kH; y++) {
        int x = (y * 13) % (kW - width + 1);
        for (int i = 0; i < width; i += chunk)
            DynRun(tables, stats != nullptr, i, y * kW + x + i, std::min(width - i, chunk),
                   b, t, tg, &df, lut, out + y * width + i);
    }
    if (stats) {
        stats[0] = df.sumOwn;
        stats[1] = df.sumOther;
        stats[2] = df.n;
    }
}
}
""")
print(r"""
int main(int argc, char **argv)
{
    bool bandTest = argc == 2 && !strcmp(argv[1], "band");
    bool edgeTest = argc == 2 && !strcmp(argv[1], "edge");
    if (argc > 1 && !bandTest && !edgeTest) return 2;
    std::vector<uint8_t> b(kW*kH), t(kW*kH);
    std::vector<uint32_t> a(kW*kH), z(kW*kH);
    std::vector<float> lat(old::kLatW * old::kLatH * 4);
    uint8_t lut[256];
    for (int i = 0; i < 256; i++) lut[i] = (uint8_t)(i * 113);
    uint32_t seed = 77;
    auto rnd = [&]() { return seed = 1664525u * seed + 1013904223u; };
    for (auto &v : b) v = rnd() >> 24;
    for (auto &v : t) v = rnd() >> 24;
    size_t compared = 0;
    for (int frame = 0; frame < 24; ++frame) {
        for (size_t j = 0; j < lat.size(); ++j) {
            int cell = j / 4;
            int xy = j % 2 ? cell / old::kLatW : cell % old::kLatW;
            lat[j] = xy * 8 + ((int)(rnd() >> 16) - 32768) / 2048.0f;
            if (frame % 4 == 0 && rnd() % 11 == 0) lat[j] = -1e6f;
        }
        const int widths[] = {640, 73, 31, 1, 127, 56};
        const int chunks[] = {64, 7, 19, 1, 63};
        int w = widths[frame % 6], chunk = chunks[frame % 5];
        int tg = 128 + rnd() % 897, gain = 128 + rnd() % 897;
        for (int band = 0; band < 2; band++) {
            double stats[2][3] = {};
            std::fill_n(a.begin(), w*kH, 0);
            std::fill_n(z.begin(), w*kH, ~0u);
            for (int i = 0; i < 2; ++i)
                (i ? current::render : old::render)(b.data(), frame % 3 ? t.data() : nullptr, tg,
                    gain, frame == 0 ? nullptr : lat.data(), lut, (i ? z : a).data(), w, chunk,
                    band ? stats[i] : nullptr);
            if (a != z || !std::equal(stats[0], stats[0]+3, stats[1])) {
                fprintf(stderr, "mismatch in frame %d, band %d\n", frame, band);
                return 1;
            }
            compared += w * kH;
        }
    }
    printf("%zu synthetic pixels matched\n", compared);
    if (edgeTest)
        for (size_t j = 0; j < lat.size(); j += 4) lat[j] = 16 + (j/4 % 16);
    double sums[2][3] = {};
    std::vector<double> times[2];
    for (int round = 0; round < 101; ++round) {
        for (int pass = 0; pass < 2; ++pass) {
            int i = pass ^ (round & 1);
            auto start = std::chrono::steady_clock::now();
            for (int rep = 0; rep < 8; rep++)
                (i ? current::render : old::render)(b.data(), t.data(), 300, 278, lat.data(),
                    lut, (i ? z : a).data(), 56, 64, bandTest ? sums[i] : nullptr);
            auto elapsed = std::chrono::steady_clock::now() - start;
            if (round) times[i].push_back(std::chrono::duration<double, std::micro>(elapsed).count() / 8);
        }
    }
    if (a != z || !std::equal(sums[0], sums[0]+3, sums[1])) return 1;
    for (auto &v : times) std::sort(v.begin(), v.end());
    printf("%s, median us: old %.2f, current %.2f\n", bandTest ? "Band" : edgeTest ? "Edge" : "Far",
           (times[0][49]+times[0][50])/2, (times[1][49]+times[1][50])/2);
}
""")
