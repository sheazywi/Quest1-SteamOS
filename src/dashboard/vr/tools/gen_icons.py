#!/usr/bin/env python3
"""Generates src/ui/material_icons.rs: the panel's icons as cairo path operations, from an open icon pack.

Google's Material Icons (Apache 2.0, @material-design-icons/svg 0.14.13, filled) and two of Pictogrammers'
Material Design Icons (@mdi/svg 7.4.47, Pictogrammers Free License, Apache 2.0). The licences are in
src/ui/icons/. Not Valve's or Meta's artwork. Run: python3 tools/gen_icons.py (needs network)."""
import math, re, urllib.request

MATERIAL = "https://cdn.jsdelivr.net/npm/@material-design-icons/svg@0.14.13/filled/%s.svg"
MDI = "https://cdn.jsdelivr.net/npm/@mdi/svg@7.4.47/svg/%s.svg"
ICONS = [  # Rust name, pack, file
    ("HOME", MATERIAL, "home"), ("LIBRARY", MDI, "view-grid"), ("STORE", MATERIAL, "sell"),
    ("FRIENDS", MATERIAL, "group"), ("MEDIA", MATERIAL, "photo"), ("DOWNLOADS", MATERIAL, "download"),
    ("SETTINGS", MATERIAL, "settings"), ("SCREEN", MATERIAL, "desktop_windows"),
    ("POWER", MATERIAL, "power_settings_new"), ("MENU", MATERIAL, "menu"), ("SOUND", MATERIAL, "volume_up"),
    ("BELL", MATERIAL, "notifications"), ("WIFI", MATERIAL, "wifi"), ("SEARCH", MATERIAL, "search"),
    ("CLOSE", MATERIAL, "close"), ("BACK", MATERIAL, "arrow_back"), ("PREV", MATERIAL, "chevron_left"),
    ("NEXT", MATERIAL, "chevron_right"), ("PLUS", MATERIAL, "add"), ("MINUS", MATERIAL, "remove"),
    ("REFRESH", MATERIAL, "refresh"), ("SORT", MATERIAL, "sort"), ("PLAY", MATERIAL, "play_arrow"),
    ("HEADSET", MDI, "google-cardboard"), ("BLUETOOTH", MATERIAL, "bluetooth"), ("CHART", MATERIAL, "bar_chart"),
    ("NEWS", MATERIAL, "newspaper"), ("DOWN", MATERIAL, "expand_more"), ("SUN", MATERIAL, "light_mode"),
    ("POINTER", MATERIAL, "ads_click"), ("HELP", MATERIAL, "help"), ("GLOBE", MATERIAL, "public"),
    ("CARD", MATERIAL, "credit_card"), ("HIDDEN", MATERIAL, "visibility_off"), ("PENCIL", MATERIAL, "edit"),
    ("LEAVE", MATERIAL, "logout"), ("PAD", MATERIAL, "sports_esports"), ("CART", MATERIAL, "shopping_cart"),
    ("KEYBOARD", MATERIAL, "keyboard"), ("SHARE", MATERIAL, "open_in_new"), ("CAST", MATERIAL, "present_to_all"),
    ("DOTS", MATERIAL, "more_vert"), ("PERSON", MATERIAL, "accessibility_new"),
    # the settings menu, after the web copy's list (2026-12-15)
    ("CLOUD", MDI, "cloud-sync"), ("MIC", MATERIAL, "mic"), ("RSS", MATERIAL, "rss_feed"),
    ("DRIVE", MDI, "harddisk"), ("ACCESS", MATERIAL, "accessibility"), ("ALERT", MATERIAL, "error"),
    ("OVERLAY", MATERIAL, "picture_in_picture_alt"), ("FAMILY", MATERIAL, "family_restroom"),
    ("REMOTE", MATERIAL, "cast"), ("REC", MDI, "record-rec"),
    # 2026-12-16: the settings tabs' glyphs, chosen against Steam's own dashboard icons
    ("BOLT", MATERIAL, "bolt"),
]

def arc(x0, y0, rx, ry, phi, fa, fs, x, y):
    """SVG arc to cubic Beziers (the SVG implementation notes, F.6.5)."""
    if rx == 0 or ry == 0:
        return [("L", x, y)]
    phi = math.radians(phi); c, s = math.cos(phi), math.sin(phi)
    dx, dy = (x0 - x) / 2, (y0 - y) / 2
    x1, y1 = c * dx + s * dy, -s * dx + c * dy
    rx, ry = abs(rx), abs(ry)
    lam = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry)
    if lam > 1:
        rx, ry = rx * math.sqrt(lam), ry * math.sqrt(lam)
    num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1
    den = rx * rx * y1 * y1 + ry * ry * x1 * x1
    k = math.sqrt(max(0, num / den)) * (-1 if fa == fs else 1)
    cxp, cyp = k * rx * y1 / ry, -k * ry * x1 / rx
    cx, cy = c * cxp - s * cyp + (x0 + x) / 2, s * cxp + c * cyp + (y0 + y) / 2
    ang = lambda ux, uy, vx, vy: math.atan2(ux * vy - uy * vx, ux * vx + uy * vy)
    t1 = ang(1, 0, (x1 - cxp) / rx, (y1 - cyp) / ry)
    dt = ang((x1 - cxp) / rx, (y1 - cyp) / ry, (-x1 - cxp) / rx, (-y1 - cyp) / ry)
    if not fs and dt > 0: dt -= 2 * math.pi
    if fs and dt < 0: dt += 2 * math.pi
    n = max(1, math.ceil(abs(dt) / (math.pi / 2) - 1e-9)); step = dt / n
    out = []
    for i in range(n):
        a, b = t1 + i * step, t1 + (i + 1) * step
        al = 4 / 3 * math.tan((b - a) / 4)
        pts = []
        for ang_, sign in ((a, 1), (b, 1)):
            pts.append((math.cos(ang_), math.sin(ang_)))
        def tr(px, py):
            px, py = px * rx, py * ry
            return (c * px - s * py + cx, s * px + c * py + cy)
        p1 = tr(math.cos(a) - al * math.sin(a), math.sin(a) + al * math.cos(a))
        p2 = tr(math.cos(b) + al * math.sin(b), math.sin(b) - al * math.cos(b))
        p3 = tr(math.cos(b), math.sin(b))
        out.append(("B", *p1, *p2, *p3))
    return out

def parse(d):
    toks = re.findall(r"[MmLlHhVvCcSsQqTtAaZz]|-?\d*\.?\d+(?:e-?\d+)?", d)
    # the arc flags may be glued to the next number ("0 0,0"): expanded by the tokenizer above only when separated
    ops, i, cmd = [], 0, None
    x = y = sx = sy = 0.0; lc = None
    def num():
        nonlocal i; v = float(toks[i]); i += 1; return v
    while i < len(toks):
        if re.match(r"[A-Za-z]", toks[i]): cmd = toks[i]; i += 1
        rel = cmd.islower(); C = cmd.upper()
        ox, oy = (x, y) if rel else (0, 0)
        if C == "Z":
            ops.append(("Z",)); x, y = sx, sy; lc = None; continue
        if C == "M":
            x, y = num() + ox, num() + oy; sx, sy = x, y; ops.append(("M", x, y)); cmd = "l" if rel else "L"; lc = None
        elif C == "L":
            x, y = num() + ox, num() + oy; ops.append(("L", x, y)); lc = None
        elif C == "H":
            x = num() + ox; ops.append(("L", x, y)); lc = None
        elif C == "V":
            y = num() + oy; ops.append(("L", x, y)); lc = None
        elif C == "C":
            a = [num() + (ox if k % 2 == 0 else oy) for k in range(6)]
            ops.append(("B", *a)); lc = (a[2], a[3]); x, y = a[4], a[5]
        elif C == "S":
            a = [num() + (ox if k % 2 == 0 else oy) for k in range(4)]
            c1 = (2 * x - lc[0], 2 * y - lc[1]) if lc else (x, y)
            ops.append(("B", *c1, *a)); lc = (a[0], a[1]); x, y = a[2], a[3]
        elif C == "Q":
            a = [num() + (ox if k % 2 == 0 else oy) for k in range(4)]
            ops.append(("B", x + 2 / 3 * (a[0] - x), y + 2 / 3 * (a[1] - y), a[2] + 2 / 3 * (a[0] - a[2]), a[3] + 2 / 3 * (a[1] - a[3]), a[2], a[3]))
            x, y = a[2], a[3]; lc = None
        elif C == "A":
            rx, ry, ph = num(), num(), num()
            # flags can be glued: "0 0,0" is fine, "00" is not handled by the packs used
            fa, fs = int(num()), int(num())
            nx, ny = num() + ox, num() + oy
            ops.extend(arc(x, y, rx, ry, ph, fa, fs, nx, ny)); x, y = nx, ny; lc = None
        else:
            raise SystemExit("unsupported path command " + cmd)
    return ops

def fmt(v): return ("%.3f" % v).rstrip("0").rstrip(".") if "." in ("%.3f" % v) else "%.3f" % v
out = ["// Generated by tools/gen_icons.py: Google's Material Icons and Pictogrammers' MDI (Apache 2.0). Do not edit.",
       "// Each is a 24 x 24 path, filled non-zero.", ""]
for name, base, file in ICONS:
    svg = urllib.request.urlopen(base % file).read().decode()
    ds = re.findall(r' d="([^"]+)"', svg)
    ops = [op for d in ds for op in parse(d)]
    body = ", ".join({"M": "M(%s,%s)", "L": "L(%s,%s)", "B": "B(%s,%s,%s,%s,%s,%s)", "Z": "Z"}[o[0]] % tuple(
        (fmt(v) if "." in fmt(v) else fmt(v) + ".") for v in o[1:]) for o in ops)
    out.append("const M_%s: &[Op] = &[%s];" % (name, body))
open("src/ui/material_icons.rs", "w", newline="\n", encoding="utf-8").write("\n".join(out) + "\n")
print(len(ICONS), "icons")
