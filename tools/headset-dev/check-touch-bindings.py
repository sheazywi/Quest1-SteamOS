"""Validate the project Touch bindings or an installed input directory."""
import json
from pathlib import Path
import sys

root = Path(__file__).resolve().parents[2]
inputs = Path(sys.argv[1]) if len(sys.argv) > 1 else root / "src/steamvr-quest1/quest1/resources/input"


def load(name):
    return json.loads((inputs / f"quest1_touch_{name}_bindings.json").read_text())


dashboard = load("vrcompositor")
assert dashboard["options"]["mirror_actions"] is False
for group, actions in (
    ("system", {"single": "toggledashboard", "double": "toggleroomview"}),
    ("quickrecenter", {"long": "Recenter"}),
):
    key = "/actions/" + group
    source, = dashboard["bindings"][key]["sources"]
    assert source["path"] == "/user/hand/right/input/system"
    for gesture, action in actions.items():
        assert source["inputs"][gesture]["output"] == f"{key}/in/{action}"
    if group == "quickrecenter":
        assert float(source["parameters"]["long_press_delay"]) == 1.0

legacy = load("legacy")
assert legacy["options"]["mirror_actions"] is False
sources = legacy["bindings"]["/actions/legacy"]["sources"]
menu = {s["path"] for s in sources if s["inputs"].get("click", {}).get("output")
        == "/actions/legacy/in/left_applicationmenu_press"}
assert menu == {"/user/hand/left/input/menu", "/user/hand/left/input/y"}
profile = json.loads((inputs / "quest1_touch_profile.json").read_text())["input_source"]
assert profile["/input/menu"]["side"] == "left"
assert profile["/input/system"]["side"] == "right"
if len(sys.argv) == 1:
    shim = (root / "src/v4l2shim/quest1_vrlink.c").read_text()
    assert '"/user/hand/left/input/dpad_left/click", "/user/hand/left/input/system/click"' in shim
print("Right dashboard, room view and recenter. Left application menu.")
