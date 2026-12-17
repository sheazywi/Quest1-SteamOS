# UI style rules: the SteamOS look

For an agent (or a person) designing or changing an interface that should look and behave like SteamOS in VR.
Read sections 1 and 2 every time. The rest is for lookup.

Values come from a local copy of SteamOS's dashboard and from what we measured on the headset (December 2026).
They are facts about how it looks. **Never copy Valve's CSS, code, icons, images, logo or the Motiva Sans font.**
Draw your own icons and art, and use an open font (Noto Sans, Inter, Open Sans).

![Anatomy of the dashboard](anatomy.svg)

## 1. Ten rules

1. **Dark, blue-grey, quiet.** The interface is almost black with a blue cast. Game art supplies the colour.
2. **One accent.** Blue `#1a9fff` means "selected" or "this is interactive". Green means "play" or "online".
   Red means "destructive" or "problem". Do not add a fourth.
3. **Layer by lightness, not by borders.** A thing in front is a lighter grey than what it sits on. Avoid outlines.
4. **Focus turns white.** The thing under the pointer or the stick gets a light fill with dark text, or a white
   outline. It must be obvious from two metres away.
5. **Big targets.** Anything clickable is at least 40 px tall, never under 32 px.
6. **Few words.** Buttons are a verb or two: "Play", "Install", "View in Store". Labels of sections are short.
7. **Small radii inside, soft corners outside.** 2 to 4 px on controls and cards, 10 to 14 px on the windows.
8. **Windows are solid and cut apart.** In VR the menu, page and taskbar are separate opaque pieces with clear
   room between them. No see-through backgrounds.
9. **Move fast, then settle.** 50 ms for a colour change, about 300 ms for a size change. No bouncing.
10. **Never invent data.** No data means an empty state with one plain sentence, not a placeholder number.

## 2. Never

- Pure white or pure black as a large surface.
- Gradients on text, neon glows, glass blur, emoji as icons.
- More than one primary button in a view.
- Centred paragraphs, or body text under 12 px (in VR, under 14 px is hard to read).
- A button that buys, signs out or deletes without a confirmation.
- Anything that moves by itself near the middle of the view in VR.

## 3. Colours

| Name | Hex | Use |
|---|---|---|
| base | `#0e141b` | window background, side menu, taskbar |
| deep | `#090e13` | page body |
| topbar | `#04070a` | the top bar |
| panel | `#171d25` | raised surface |
| card | `#1d1f23` | a row on the page |
| raised | `#23262e` | a control on a row, a list behind a menu |
| control | `#3d4450` | button or dropdown on a card, dividers |
| note | `#636b74` | notes, disabled text |
| muted | `#8b929a` | inactive icons, hints, "Back" |
| body | `#acb2b8` | ordinary text |
| text | `#dcdedf` | main text |
| bright | `#f1f2f3` | titles, focused fill |
| blue | `#1a9fff` | accent, links, selection |
| link | `#67c1f5` | links on store-like pages |
| green | `#59bf40` | online, success, on |
| play | `#4c9a2a` | the Play button |
| red | `#d94b45` | errors, destructive |
| store | `#1b2838` / `#16202d` | store page and its boxes |

Modal scrim: black at 85 %. Page background may fade from `#060a0e` (top left) to `#0e141b`.
The one decorative gradient is cyan to blue, `#00ccff` to `#3366ff`, for library highlights.

![Components and colours](components.svg)

## 4. Type

- One family, sans-serif. Weights: 400 for text, 500 for labels, 700 to 800 for titles and buttons.
- Sizes: 12, 14, 16 (body), 18, 22, 28.
- Section headings are 18 to 22 px bold, sentence case. Small tab labels and field names are UPPERCASE, 12 to 14 px,
  bold.
- Left aligned. Numbers that change (time, speed) keep their place.

## 5. Layout

On a 1024 x 608 panel (ours). Scale by the panel width for other sizes.

| Piece | Size |
|---|---|
| side menu (rail) | 54 px wide, one 54 px square per entry, 12 px from the page |
| top bar | 40 px: "Back" (about 108 px), then search |
| page margin | 27 px left and right |
| taskbar (dock) | 860 x 50 px, centred under the page, 40 px buttons |
| game tile | portrait 2:3 (600 x 900 art) or wide about 2.14:1 (460 x 215 art) |
| gap between tiles | 10 to 12 px |

A page reads top to bottom: what you are looking at, the one main action, then details.

## 6. States

| State | Look |
|---|---|
| rest | muted icon or `raised` fill |
| hover / focus | fill `bright` with `#0e141b` ink, or a white outline; tiles grow a little (scale 1.05 to 1.1) |
| pressed | 20 % brighter, immediately |
| selected (the page you are on) | white block with `#3d4450` glyph, or a 3 px blue bar at its left |
| disabled | `note` text, no hover |
| loading | one sentence ("Loading library…"), never a fake list |
| empty | dashed frame or one centred sentence |
| error | what happened and what to do, in one sentence |

## 7. Motion

| What | Time | Curve |
|---|---|---|
| hover colour | 50 ms | ease-out |
| focus size | 320 ms | `cubic-bezier(0.17, 0.45, 0.14, 0.83)` |
| fade in | 200 to 400 ms | `cubic-bezier(0, 0.7, 0.8, 1)` |
| press | 50 ms | |

## 8. In VR

- Windows curve around the user: curvature = width / (2π × distance). A cylinder centred near the head.
- Distance: SteamVR uses about 0.93 m (near), 1.05 m (middle), 1.2 m (far).
- The side menu and taskbar come closer than the page and turn toward the eyes. The taskbar tips up (SteamVR: 40°).
- A thin grab bar under everything moves the whole dashboard: a 12 px pill, grey, white and a tenth longer when
  pointed at. It keeps facing the user and never rolls.
- Haptic tick on the grab bar: hover (light), grab (strong), release (medium).
- The dashboard stays in the room. It must not follow the head.
- Put the most used things near the middle and a little below eye level. Avoid corners.

## 9. Terms

| Term | Meaning |
|---|---|
| Big Picture / Gamepad UI | Steam's full-screen interface for controllers; SteamOS shows it |
| SteamVR dashboard | the window that opens over VR with the system button |
| page | the large window showing Home, Library, Store and the rest |
| side menu, rail | the column of icons that switches pages |
| top bar, header | the strip with "Back" and search |
| taskbar, dock, control bar | the bar below: volume, home, notifications, batteries, clock |
| grab bar, grab handle | the thin line you drag to move the dashboard |
| quick access, glance | a small popup with volume, brightness and shortcuts |
| capsule | a game's cover image; portrait (library) or wide (header) |
| hero | the large image across the top of a game's page |
| tile, card | one clickable block in a row or grid |
| pill tabs | tabs as rounded labels, the current one filled |
| segmented control | two or three joined buttons, one chosen (ALL / VR / NON-VR) |
| primary button | the one main action of a view |
| focus | what the controller or laser is on now |
| hover | pointed at with the laser, not yet pressed |
| scrim | the dark layer behind a popup |
| modal | a popup that must be answered before anything else |
| toast | a short message that appears and leaves by itself |
| tooltip, hint | the name shown beside an icon you point at |
| breadcrumb | "Back", the way to where you came from |
| overlay | a flat or curved picture SteamVR draws in the world |
| curvature | how much a window bends around you |
| laser | the controller's pointing ray |
| haptics | the controller's vibration |
| theater mode | a game or desktop on a large screen in VR |
| empty state | what a view shows when it has nothing |

## 10. Before you say it is done

- [ ] Only the colours above, one primary button, no new accent.
- [ ] Every target at least 40 px (32 px at the very least), with a visible focus state.
- [ ] Empty, loading and error states drawn.
- [ ] No Valve or Meta files, icons, logo or font; no real names, avatars or account data in samples.
- [ ] Looked at as a picture, and in VR: judged by someone wearing the headset. Say if it was not.
