"""Draws the style sheet's pictures (original art, invented games): python make_art.py"""
import os

HERE = os.path.dirname(os.path.abspath(__file__))
FONT = "'Noto Sans', 'Segoe UI', 'Open Sans', sans-serif"
BASE, DEEP, TOP, PANEL, CARD, RAISED, CONTROL = "#0e141b", "#090e13", "#04070a", "#171d25", "#1d1f23", "#23262e", "#3d4450"
NOTE, MUTED, BODY, TEXT, BRIGHT = "#636b74", "#8b929a", "#acb2b8", "#dcdedf", "#f1f2f3"
BLUE, LINK, GREEN, PLAY, RED = "#1a9fff", "#67c1f5", "#59bf40", "#4c9a2a", "#d94b45"


def rect(x, y, w, h, fill, r=0, extra=""):
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{r}" fill="{fill}" {extra}/>'


def text(x, y, s, size=14, fill=TEXT, weight=400, anchor="start", extra=""):
    s = s.replace("&", "&amp;").replace("<", "&lt;")
    return (f'<text x="{x}" y="{y}" font-size="{size}" fill="{fill}" font-weight="{weight}" '
            f'text-anchor="{anchor}" {extra}>{s}</text>')


def svg(name, w, h, body, defs=""):
    out = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}" '
           f'font-family="{FONT}">\n<defs>{defs}</defs>\n' + "\n".join(body) + "\n</svg>\n")
    with open(os.path.join(HERE, name), "w", encoding="utf-8", newline="\n") as f:
        f.write(out)


def grad(i, a, b, x2=0, y2=1):
    return (f'<linearGradient id="{i}" x1="0" y1="0" x2="{x2}" y2="{y2}">'
            f'<stop offset="0" stop-color="{a}"/><stop offset="1" stop-color="{b}"/></linearGradient>')


# Six invented games, each a small drawing of its own.
def cover(kind, x, y, w, h, title, r=3):
    cid = f"c{kind}{int(x)}{int(y)}"
    o = [f'<clipPath id="{cid}">{rect(x, y, w, h, "#000", r)}</clipPath><g clip-path="url(#{cid})">']
    cx, cy = x + w / 2, y + h / 2
    if kind == 0:  # a ridge at dusk
        o += [rect(x, y, w, h, "url(#dusk)"), f'<circle cx="{x + w * .68}" cy="{y + h * .34}" r="{h * .13}" fill="#ffd9a0"/>']
        for i, c in enumerate(("#7a4a6e", "#4a2f5c", "#24183a")):
            b = y + h * (.55 + i * .13)
            o.append(f'<path d="M{x} {b + h * .08} L{x + w * .22} {b - h * .13} L{x + w * .42} {b + h * .02} '
                     f'L{x + w * .66} {b - h * .17} L{x + w} {b + h * .06} V{y + h} H{x} Z" fill="{c}"/>')
    elif kind == 1:  # a ringed planet
        o += [rect(x, y, w, h, "url(#space)")]
        o += [f'<circle cx="{x + w * ((i * 37) % 97) / 97}" cy="{y + h * ((i * 53) % 89) / 89}" r="1.3" fill="#cfe8ff"/>' for i in range(30)]
        rad = min(w, h) * .26
        o += [f'<circle cx="{cx}" cy="{cy}" r="{rad}" fill="url(#planet)"/>',
              f'<ellipse cx="{cx}" cy="{cy}" rx="{rad * 1.8}" ry="{rad * .42}" fill="none" stroke="#9fe6ff" stroke-width="3" '
              f'transform="rotate(-18 {cx} {cy})"/>']
    elif kind == 2:  # waves and a sail
        o += [rect(x, y, w, h, "url(#sea)")]
        o.append(f'<path d="M{cx} {y + h * .2} L{cx + w * .2} {y + h * .56} H{cx} Z" fill="#f4f7fa"/>')
        o.append(f'<path d="M{cx - w * .18} {y + h * .6} h{w * .42} l{-w * .07} {h * .09} h{-w * .27} Z" fill="#16324a"/>')
        for i in range(4):
            b = y + h * (.68 + i * .09)
            o.append(f'<path d="M{x} {b} q{w / 8} -{h * .05} {w / 4} 0 t{w / 4} 0 t{w / 4} 0 t{w / 4} 0 '
                     f'V{y + h} H{x} Z" fill="#0d5a7a" opacity="{.45 + i * .18}"/>')
    elif kind == 3:  # pines at night
        o += [rect(x, y, w, h, "url(#night)"), f'<circle cx="{x + w * .25}" cy="{y + h * .22}" r="{h * .08}" fill="#e8f6ee"/>']
        for i in range(9):
            tx = x + w * (i + .2) / 8.4
            th = h * (.34 + (i * 5 % 4) * .07)
            o.append(f'<path d="M{tx} {y + h - th} l{w * .09} {th} h{-w * .18} Z" fill="{"#0c2b24" if i % 2 else "#12392e"}"/>')
    elif kind == 4:  # neon grid road
        o += [rect(x, y, w, h, "url(#neon)"), f'<circle cx="{cx}" cy="{y + h * .5}" r="{h * .2}" fill="url(#sun)"/>',
              rect(x, y + h * .56, w, h * .44, "#160a2c")]
        o += [f'<path d="M{cx} {y + h * .56} L{cx + (i * w * .28)} {y + h}" stroke="#c04cff" stroke-width="1.5"/>' for i in range(-4, 5)]
        o += [f'<path d="M{x} {y + h * (.6 + .4 * (i / 5) ** 2)} h{w}" stroke="#c04cff" stroke-width="1.5"/>' for i in range(1, 6)]
    else:  # cubes
        o += [rect(x, y, w, h, "url(#amber)")]
        s = min(w, h) * .2
        for dx, dy in ((0, -1.05), (-.9, .5), (.9, .5)):
            px, py = cx + dx * s, cy + dy * s
            o.append(f'<path d="M{px} {py - s} l{s * .87} {s * .5} l{-s * .87} {s * .5} l{-s * .87} {-s * .5} Z" fill="#ffe0a3"/>'
                     f'<path d="M{px - s * .87} {py - s * .5} l{s * .87} {s * .5} v{s} l{-s * .87} {-s * .5} Z" fill="#c8802c"/>'
                     f'<path d="M{px + s * .87} {py - s * .5} l{-s * .87} {s * .5} v{s} l{s * .87} {-s * .5} Z" fill="#8c531c"/>')
    o.append(rect(x, y + h * .7, w, h * .3, "url(#shade)"))
    o.append(text(x + 10, y + h - 11, title, max(11, min(18, int(w / 11))), BRIGHT, 800))
    o.append("</g>")
    return "".join(o)


ART = (grad("dusk", "#ff9a6b", "#5b3a78") + grad("space", "#081433", "#1c2f6b") + grad("planet", "#7fd8ff", "#2350a8", 1, 1)
       + grad("sea", "#7fd0e6", "#1b6e93") + grad("night", "#123a4a", "#0a1c22") + grad("neon", "#2a0f55", "#d2508c")
       + grad("sun", "#ffe58a", "#ff5a7a") + grad("amber", "#f0a646", "#5a2f12", 1, 1)
       + '<linearGradient id="shade" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#000" stop-opacity="0"/>'
         '<stop offset="1" stop-color="#000" stop-opacity=".75"/></linearGradient>')
NAMES = ("RIDGELINE", "HALO DRIFT", "TIDEWAKE", "PINEHOLLOW", "NIGHTGRID", "CUBEWORKS")


def icon(kind, x, y, c):
    s = f'stroke="{c}" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"'
    d = {"home": "M-9 0 L0 -8 L9 0 M-6 -1 V8 H6 V-1",
         "grid": "M-8 -8 h6 v6 h-6 Z M2 -8 h6 v6 h-6 Z M-8 2 h6 v6 h-6 Z M2 2 h6 v6 h-6 Z",
         "tag": "M-8 -8 H1 L9 0 L0 9 L-8 1 Z M-4 -4 h.1",
         "people": "M-3 -3 m-3 0 a3 3 0 1 0 6 0 a3 3 0 1 0 -6 0 M-10 8 c0 -8 14 -8 14 0 M4 -5 a3 3 0 0 1 0 6 M6 2 c3 1 4 3 4 6",
         "down": "M0 -9 V3 M-5 -2 L0 3 L5 -2 M-8 8 H8",
         "gear": "M0 -3 a3 3 0 1 0 .1 0 M0 -9 v3 M0 6 v3 M-9 0 h3 M6 0 h3 M-6 -6 l2 2 M4 4 l2 2 M6 -6 l-2 2 M-4 4 l-2 2",
         "bell": "M-7 5 H7 L5 2 V-2 C5 -10 -5 -10 -5 -2 V2 Z M-2 8 h4",
         "menu": "M-8 -6 H8 M-8 0 H8 M-8 6 H8",
         "sound": "M-8 -3 h4 l5 -5 v16 l-5 -5 h-4 Z M5 -4 c3 2 3 6 0 8",
         "search": "M-1 -2 m-6 0 a6 6 0 1 0 12 0 a6 6 0 1 0 -12 0 M4 3 l5 5",
         "back": "M8 0 H-8 M-2 -6 L-8 0 L-2 6"}[kind]
    return f'<path transform="translate({x} {y})" d="{d}" {s}/>'


RAIL = ("home", "grid", "tag", "people", "down", "gear")


def windows(ox, oy):
    """The three windows, flat, 1024 x 608 with the sizes of the rules."""
    o = [f'<g transform="translate({ox} {oy})">', rect(10, 88, 54, 378, BASE, 14)]
    for i, k in enumerate(RAIL):
        cy = 88 + i * 54 + 27
        if i == 0:
            o.append(rect(10, 88, 54, 54, "#fff", 8))
        o.append(icon(k, 37, cy, CONTROL if i == 0 else MUTED))
    o.append(f'<circle cx="37" cy="439" r="12" fill="url(#space)"/>')
    o += [f'<clipPath id="page{ox}">{rect(76, 0, 948, 542, "#000", 14)}</clipPath><g clip-path="url(#page{ox})">',
          rect(76, 0, 948, 542, DEEP), rect(76, 0, 948, 40, TOP), icon("back", 106, 20, MUTED), text(124, 25, "Back", 15, MUTED, 500),
          rect(184, 0, 1, 40, RAISED), icon("search", 208, 20, MUTED),
          text(228, 25, "Search for games or profiles...", 14, MUTED, 400, extra='font-style="italic"'),
          text(103, 80, "Recent Games", 20, BRIGHT, 800), cover(0, 103, 96, 430, 200, NAMES[0])]
    for i in range(1, 5):
        o.append(cover(i, 545 + (i - 1) * 145, 96, 134, 200, NAMES[i]))
    o += [text(103, 320, "Ridgeline", 15, BRIGHT, 800), text(103, 339, "LAST TWO WEEKS: 6 HRS", 11, MUTED, 700),
          rect(670, 312, 150, 36, CONTROL, 3), text(745, 335, "Play in Theater", 13, BRIGHT, 700, "middle"),
          rect(830, 312, 167, 36, PLAY, 3), text(913, 335, "Play in VR", 13, BRIGHT, 700, "middle"),
          rect(392, 372, 122, 32, RAISED, 16), text(453, 393, "WHAT'S NEW", 12, BRIGHT, 700, "middle"),
          text(570, 393, "FRIENDS", 12, TEXT, 700, "middle"), text(690, 393, "RECOMMENDED", 12, TEXT, 700, "middle")]
    for i in range(4):
        o.append(cover((i + 5) % 6, 103 + i * 228, 436, 218, 124, NAMES[(i + 5) % 6]))
    o += ["</g>", rect(112, 552, 860, 50, BASE, 14), icon("menu", 143, 577, BRIGHT), text(196, 583, "−", 20, BODY, 400, "middle"),
          icon("sound", 232, 577, BRIGHT), text(268, 584, "+", 20, BODY, 400, "middle"), rect(486, 557, 52, 40, RAISED, 4),
          icon("home", 512, 577, BRIGHT), icon("grid", 570, 577, BRIGHT), icon("bell", 712, 577, BRIGHT)]
    for i, k in enumerate("LRH"):
        o += [text(787 + i * 29, 569, k, 10, BRIGHT, 800, "middle"), rect(776 + i * 29, 580, 22, 9, RAISED, 2),
              rect(778 + i * 29, 582, (16, 11, 17)[i], 5, GREEN, 1)]
    o += [text(940, 582, "9:41 PM", 14, BRIGHT, 700, "end"), rect(412, 622, 200, 6, MUTED, 3), "</g>"]
    return "".join(o)


def anatomy():
    b = [rect(0, 0, 1440, 800, "url(#room)", 0), windows(200, 80)]

    def call(x, y, x2, y2, label, sub, anchor="start"):
        start = y + 20 if y < y2 else y - 2
        b.append(f'<path d="M{x + 30} {start} L{x2} {y2}" stroke="{LINK}" stroke-width="1.5"/><circle cx="{x2}" cy="{y2}" r="4" fill="{LINK}"/>')
        b.append(text(x, y - 8 if y < y2 else y + 18, label, 16, BRIGHT, 800, anchor))
        b.append(text(x, y + 10 if y < y2 else y + 36, sub, 12, BODY, 400, anchor))

    call(40, 80, 222, 190, "Side menu", "rail: switches pages")
    call(380, 38, 380, 96, "Top bar", "Back, then search")
    call(920, 38, 920, 176, "Capsule / tile", "one game, one click")
    call(1270, 310, 1150, 408, "Primary button", "one per view")
    call(1270, 470, 945, 470, "Pill tabs", "current one filled")
    call(1270, 640, 1160, 655, "Taskbar", "dock, control bar")
    call(470, 752, 640, 705, "Grab bar", "drag to move everything")
    call(40, 610, 270, 600, "Clear gap", "windows are cut apart")
    svg("anatomy.svg", 1440, 800, b, ART + grad("room", "#0a2250", "#02060f"))


def components():
    b = [rect(0, 0, 1440, 1000, DEEP), text(40, 56, "Colours", 26, BRIGHT, 800)]
    sw = (("base", BASE), ("deep", DEEP), ("panel", PANEL), ("card", CARD), ("raised", RAISED), ("control", CONTROL),
          ("muted", MUTED), ("body", BODY), ("bright", BRIGHT), ("blue", BLUE), ("green", GREEN), ("play", PLAY), ("red", RED))
    for i, (n, c) in enumerate(sw):
        x = 40 + i * 105
        b += [rect(x, 76, 94, 70, c, 6, f'stroke="{CONTROL}"'), text(x, 166, n, 13, TEXT, 700), text(x, 183, c, 12, MUTED)]
    b.append(text(40, 244, "Buttons and states", 26, BRIGHT, 800))
    states = (("Rest", CONTROL, BRIGHT, ""), ("Focus", BRIGHT, BASE, ""), ("Pressed", "#4a5261", BRIGHT, ""),
              ("Disabled", RAISED, NOTE, ""), ("Play", PLAY, BRIGHT, ""), ("Install", BLUE, BRIGHT, ""), ("Remove", RED, BRIGHT, ""))
    for i, (n, fill, ink, _) in enumerate(states):
        x = 40 + i * 195
        b += [rect(x, 268, 172, 44, fill, 3), text(x + 86, 296, n, 15, ink, 700, "middle")]
    b += [text(40, 376, "Controls", 26, BRIGHT, 800), rect(40, 398, 640, 200, PANEL, 6),
          text(64, 436, "24-hour clock", 15, BRIGHT, 500), text(64, 456, "Show times in 24-hour format", 12, MUTED),
          rect(596, 424, 60, 30, BLUE, 15), f'<circle cx="641" cy="439" r="12" fill="#fff"/>',
          rect(64, 476, 592, 1, CONTROL), text(64, 508, "Volume", 15, BRIGHT, 500),
          rect(300, 500, 356, 6, CONTROL, 3), rect(300, 500, 232, 6, BLUE, 3), f'<circle cx="532" cy="503" r="11" fill="#fff"/>',
          rect(64, 530, 592, 1, CONTROL), text(64, 566, "Language", 15, BRIGHT, 500),
          rect(476, 544, 180, 36, CONTROL, 3), text(492, 567, "English", 14, BRIGHT), text(636, 567, "▾", 14, BRIGHT, 400, "middle")]
    b += [rect(720, 398, 680, 200, PANEL, 6), rect(744, 424, 130, 34, RAISED, 17), text(809, 446, "ALL GAMES", 12, BRIGHT, 700, "middle"),
          text(934, 446, "INSTALLED", 12, TEXT, 700, "middle"), text(1046, 446, "RECENT", 12, TEXT, 700, "middle"),
          rect(744, 480, 330, 40, BASE, 20, f'stroke="{CONTROL}"'), rect(744, 480, 110, 40, "#fff", 20),
          text(799, 505, "ALL", 14, "#000", 800, "middle"), text(909, 505, "VR", 14, BRIGHT, 800, "middle"),
          text(1019, 505, "NON-VR", 14, BRIGHT, 800, "middle"),
          rect(744, 540, 326, 38, "#000", 4, 'opacity=".55"'), text(760, 564, "Ana is now playing Tidewake", 13, BRIGHT),
          rect(1130, 424, 246, 150, BASE, 6, f'stroke="{CONTROL}" stroke-dasharray="6 4"'),
          text(1253, 504, "Nothing here yet", 13, MUTED, 400, "middle")]
    b.append(text(40, 662, "Capsules (invented games)", 26, BRIGHT, 800))
    for i in range(6):
        x = 40 + i * 228
        if i == 1:
            b.append(rect(x - 3, 681, 198, 291, "#fff", 6))
        b.append(cover(i, x, 684, 192, 285, NAMES[i]))
    svg("components.svg", 1440, 1000, b, ART)


def hero():
    """The dashboard in a room, curved around the viewer."""
    b = [rect(0, 0, 1600, 900, "url(#sky)")]
    for i in range(48):
        x = i * 34 + (i * 13 % 17)
        b.append(rect(x, 0, 10 + i * 7 % 15, 640, "#2a7cff", 0, f'opacity="{.03 + (i * 11 % 7) * .012}"'))
    b.append(rect(0, 640, 1600, 260, "url(#floor)"))
    b += [f'<path d="M800 600 L{800 + i * 230} 900" stroke="#2f7fe0" stroke-width="1" opacity=".35"/>' for i in range(-8, 9)]
    b += [f'<path d="M0 {640 + i * i * 7} H1600" stroke="#2f7fe0" stroke-width="1" opacity=".3"/>' for i in range(1, 7)]
    # the three windows apart: the side menu turned toward the viewer and nearer, the taskbar nearer still
    b.append(f'<defs><g id="flat">{windows(0, 0)}</g>'
             '<clipPath id="rail"><rect x="0" y="80" width="72" height="400"/></clipPath>'
             '<clipPath id="main"><rect x="76" y="0" width="948" height="542"/></clipPath>'
             '<clipPath id="bar"><rect x="100" y="546" width="890" height="90"/></clipPath></defs>')

    def place(part, matrix):
        b.append(f'<g transform="matrix({matrix})"><use href="#flat" clip-path="url(#{part})"/></g>')

    place("main", "1.12 0 0 1.12 228 140")
    place("rail", "1.02 -0.2 0 1.24 214 96")
    place("bar", "1.2 0 0 1.16 184 117")
    b += [text(56, 70, "THE STEAMOS LOOK", 34, BRIGHT, 800), text(56, 100, "dark, rounded, solid, cut apart", 17, LINK, 500)]
    svg("hero.svg", 1600, 900, b, ART + grad("sky", "#01040c", "#0b3f9c") + grad("floor", "#04122e", "#01040a"))


anatomy()
components()
hero()
