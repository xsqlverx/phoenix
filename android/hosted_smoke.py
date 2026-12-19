"""Black-box release APK test for the disposable GitHub-hosted emulator only."""
import os
import re
import subprocess
import time
import xml.etree.ElementTree as ET

if os.environ.get("GITHUB_ACTIONS") != "true":
    raise SystemExit("Run on Actions only")
package = "dev.kenaz.phoenix.study"


def shell(*args):
    return subprocess.check_output(["adb", "shell", *map(str, args)], timeout=35).decode()


assert shell("getprop", "ro.kernel.qemu").strip() == "1"
subprocess.run(["adb", "install", "apk/app-release.apk"], check=True, timeout=90)


def nodes():
    shell("uiautomator", "dump", "/sdcard/view.xml")
    return list(ET.fromstring(shell("cat", "/sdcard/view.xml")).iter("node"))


def find(value, kind="text"):
    for _ in range(6):
        try:
            tree = nodes()
            for node in tree:
                if value == node.get(kind):
                    return node
        except (ET.ParseError, subprocess.CalledProcessError):
            pass
        time.sleep(.7)
    print("Expected", value, "found", [n.get("text") for n in nodes() if n.get("text")])
    raise RuntimeError("UI check failed")


def tap(value, kind="text"):
    element = find(value, kind)
    x, y, x2, y2 = map(int, re.findall(r"\d+", element.get("bounds")))
    assert x2 > x and y2 > y, (value, element.attrib)
    print("Tap", value, element.get("bounds"), flush=True)
    shell("input", "tap", (x+x2)//2, (y+y2)//2)
    time.sleep(.5)


def show_bottom():
    # Scroll only inside the planner. Compose can expose clipped nodes to UIAutomator.
    panel = next((node for node in nodes() if node.get("scrollable") == "true"
                  and node.get("class") != "android.widget.EditText"), None)
    if panel is None:
        return
    x, y, x2, y2 = map(int, re.findall(r"\d+", panel.get("bounds")))
    shell("input", "swipe", (x+x2)//2, y2-45, (x+x2)//2, y+45, 460)
    time.sleep(.8)


def launch():
    shell("am", "force-stop", package)
    output = shell("am", "start", "-W", "-n", package+"/dev.kenaz.phoenix.MainActivity")
    assert "Status: ok" in output, output
    find("Plan")


launch()
print("Cold launch passed", flush=True)
tap("Plan")
tap("android.widget.EditText", "class")
shell("input", "text", "TestModule")
if "mInputShown=true" in shell("dumpsys", "input_method"):
    shell("input", "keyevent", "BACK")
tap("Add task")
time.sleep(1)
tap("Done")
find("TestModule")
launch()
find("TestModule")
print("Saved task survived process death", flush=True)
tap("Calendar")
find("0 of 1 tasks complete")
tap("Plan")
tap("›")
find("Nothing planned for this day.")
tap("‹")
show_bottom()
tap("android.widget.CheckBox", "class")
time.sleep(1)
assert find("android.widget.CheckBox", "class").get("checked") == "true"
tap("Done")
find("1 of 1 tasks complete")
launch()
tap("Calendar")
find("1 of 1 tasks complete")
print("Calendar navigation and persisted completion passed")
tap("Plan")
tap("S2 class")
tap("android.widget.EditText", "class")
shell("input", "text", "SampleSubject")
time.sleep(.6)
if "mInputShown=true" in shell("dumpsys", "input_method"):
    shell("input", "keyevent", "BACK")
time.sleep(.7)
show_bottom()
tap("Add class")
time.sleep(1)
tap("Done")
launch()
find("Class · SampleSubject · Lecture")
tap("Library")
find("1 S2 subjects")
print("S2 class and subject survived process death")
