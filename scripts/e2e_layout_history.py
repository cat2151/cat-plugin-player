"""Keep layouts in the history, then choose one from the list the command palette opens.

The data dir is copied, used and put back as in `e2e_dock.py`.
1. The file holds layout A before the start; the app opens on it and keeps no layout yet.
2. The file is written with Library only: the app shows it and keeps A in `layouts\\`.
3. After the app has closed, `layouts\\` holds A and Library only.
4. After a restart, Ctrl+Shift+P, `layout history`, Enter opens the list in an OS window of
   the app owned by the main window. ↓ three times (the layout it opened on, the first layout,
   Library only, A) and Enter: the file holds A, and no layout is kept twice.
5. After the app has closed and started again, the file still holds A.
Keys go through SendInput to the window brought to the front, so run it alone:
python ~/.claude/tools/window_lock.py python scripts/e2e_layout_history.py
"""

import ctypes
import ctypes.wintypes as wintypes
import shutil
import sys
import tempfile
import time
import tomllib
from pathlib import Path

import e2e_dock as dock
from e2e_dock import DATA, EXE, LAYOUT, TITLE, close, read_layout, root_views, start, wait_for

HISTORY = DATA / "layouts"
LIST_TITLES = {"Layout history", "レイアウト履歴"}
A = """[root]
column = [
  { view = "playback" },
  { row = [{ view = "library" }, { view = "routing" }] },
]
"""
A_VIEWS = ["playback", "library", "routing"]
LIBRARY_ONLY = """[root]
view = "library"
"""
GW_OWNER = 4
VK_SHIFT, VK_CONTROL = 0x10, 0x11
VK_RETURN, VK_DOWN = 0x0D, 0x28
KEYEVENTF_KEYUP, KEYEVENTF_UNICODE = 0x0002, 0x0004
INPUT_KEYBOARD = 1
STEP = 0.3

user32 = ctypes.WinDLL("user32", use_last_error=True)
user32.GetWindow.restype = wintypes.HWND
user32.GetWindow.argtypes = [wintypes.HWND, wintypes.UINT]
user32.GetForegroundWindow.restype = wintypes.HWND
user32.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.c_void_p]
user32.SetForegroundWindow.argtypes = [wintypes.HWND]
user32.BringWindowToTop.argtypes = [wintypes.HWND]
kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)


class KEYBDINPUT(ctypes.Structure):
    _fields_ = [
        ("wVk", wintypes.WORD),
        ("wScan", wintypes.WORD),
        ("dwFlags", wintypes.DWORD),
        ("time", wintypes.DWORD),
        ("dwExtraInfo", ctypes.c_size_t),
    ]


class MOUSEINPUT(ctypes.Structure):
    _fields_ = [
        ("dx", wintypes.LONG),
        ("dy", wintypes.LONG),
        ("mouseData", wintypes.DWORD),
        ("dwFlags", wintypes.DWORD),
        ("time", wintypes.DWORD),
        ("dwExtraInfo", ctypes.c_size_t),
    ]


class INPUT(ctypes.Structure):
    class _U(ctypes.Union):
        _fields_ = [("ki", KEYBDINPUT), ("mi", MOUSEINPUT)]

    _anonymous_ = ("u",)
    _fields_ = [("type", wintypes.DWORD), ("u", _U)]


def send(*keys):
    """`keys` as (virtual key, unicode char, up)."""
    inputs = (INPUT * len(keys))()
    for item, (vk, char, up) in zip(inputs, keys):
        item.type = INPUT_KEYBOARD
        flags = KEYEVENTF_KEYUP if up else 0
        if char:
            item.ki.wScan = ord(char)
            flags |= KEYEVENTF_UNICODE
        else:
            item.ki.wVk = vk
        item.ki.dwFlags = flags
    sent = user32.SendInput(len(keys), inputs, ctypes.sizeof(INPUT))
    if sent != len(keys):
        raise OSError(f"SendInput sent {sent} of {len(keys)}: {ctypes.get_last_error()}")
    time.sleep(STEP)


def tap(vk, *held):
    send(*[(h, None, False) for h in held], (vk, None, False), (vk, None, True),
         *[(h, None, True) for h in reversed(held)])


def type_text(text):
    for char in text:
        send((0, char, False), (0, char, True))


def front(hwnd):
    """Brings `hwnd` to the front, sharing the input state of the window in front so that a
    background process may do so."""
    for _ in range(5):
        current = user32.GetForegroundWindow()
        mine = kernel32.GetCurrentThreadId()
        theirs = user32.GetWindowThreadProcessId(current, None) if current else 0
        attached = bool(theirs) and theirs != mine and user32.AttachThreadInput(mine, theirs, True)
        user32.BringWindowToTop(hwnd)
        user32.SetForegroundWindow(hwnd)
        if attached:
            user32.AttachThreadInput(mine, theirs, False)
        if wait_for(lambda: user32.GetForegroundWindow() == hwnd, 1.0):
            time.sleep(STEP)
            return True
    return False


def list_window(pid):
    return dock.find(pid, lambda t: t in LIST_TITLES)


def kept():
    """The kept layouts as tables without `name` / `pinned`, oldest first."""
    if not HISTORY.is_dir():
        return []
    found = []
    for path in sorted(HISTORY.glob("*.toml")):
        table = tomllib.loads(path.read_text(encoding="utf-8"))
        table.pop("name", None)
        table.pop("pinned", None)
        found.append(table)
    return found


def kept_views():
    return [root_views(table) for table in kept()]


def first_run(process):
    """Steps 1 and 2; returns an error or None."""
    time.sleep(1.5)
    if root_views(read_layout()) != A_VIEWS:
        return f"1: at start the file is {read_layout()}"
    if kept():
        return f"1: kept at start: {kept_views()}"
    print(f"1: opened on A {A_VIEWS}, nothing kept")
    LAYOUT.write_text(LIBRARY_ONLY, encoding="utf-8")
    if not wait_for(lambda: kept_views() == [A_VIEWS], 3.0):
        return f"2: after the edit kept {kept_views()}"
    time.sleep(1.0)
    if root_views(read_layout()) != ["library"]:
        return f"2: after the edit the file is {read_layout()}"
    print(f"2: edit to Library only -> kept {kept_views()}")
    return None


def choose(process, hwnd):
    """Step 4; returns an error or None."""
    pid = process.pid
    time.sleep(1.5)
    if not front(hwnd):
        return "4: the main window does not come to the front"
    tap(ord("P"), VK_CONTROL, VK_SHIFT)
    type_text("layout history")
    tap(VK_RETURN)
    if not wait_for(lambda: list_window(pid), 5.0):
        titles = [t for _, t in dock.windows(pid)]
        return f"4: no list window after the palette; windows {titles}"
    window = list_window(pid)
    if not wait_for(lambda: user32.GetWindow(window, GW_OWNER) == hwnd, 2.0):
        return "4: the main window does not own the list window"
    print("4: palette `layout history` -> list window owned by the main window")
    if user32.GetForegroundWindow() != window and not front(window):
        return "4: the list window does not come to the front"
    for _ in range(3):
        tap(VK_DOWN)
    if root_views(read_layout()) != ["library"]:
        return f"4: the file changed while the list was open: {read_layout()}"
    tap(VK_RETURN)
    if not wait_for(lambda: list_window(pid) is None, 3.0):
        return "4: Enter did not close the list window"
    if not wait_for(lambda: root_views(read_layout()) == A_VIEWS, 3.0):
        return f"4: after Enter the file is {read_layout()}"
    a = next(table for table in kept() if root_views(table) == A_VIEWS)
    if read_layout() != a:
        return f"4: the file {read_layout()} is not the kept A {a}"
    if sorted(map(str, kept_views())) != sorted(map(str, [A_VIEWS, ["library"]])):
        return f"4: after Enter kept {kept_views()}"
    print(f"4: down x3, Enter -> the file holds A, kept {kept_views()}")
    return None


def run():
    """Steps 1 to 5 with the app started three times; returns an error or None."""
    LAYOUT.write_text(A, encoding="utf-8")
    if HISTORY.exists():
        shutil.rmtree(HISTORY)
    process = None
    try:
        process, hwnd = start()
        if hwnd is None:
            return f"no '{TITLE}' window (exit code {process.poll()})"
        error = first_run(process) or close(process, hwnd)
        if error:
            return error
        views = kept_views()
        if sorted(map(str, views)) != sorted(map(str, [A_VIEWS, ["library"]])):
            return f"3: after the exit kept {views}"
        print(f"3: exit -> kept {views}")
        process, hwnd = start()
        if hwnd is None:
            return f"no '{TITLE}' window at the restart (exit code {process.poll()})"
        error = choose(process, hwnd) or close(process, hwnd)
        if error:
            return error
        left = LAYOUT.read_text(encoding="utf-8")
        process, hwnd = start()
        if hwnd is None:
            return f"no '{TITLE}' window at the second restart (exit code {process.poll()})"
        time.sleep(1.5)
        text = LAYOUT.read_text(encoding="utf-8")
        if text != left:
            return f"5: the layout after the restart is\n{text}\nnot\n{left}"
        print(f"5: restart -> the same file, views {root_views(read_layout())}")
        return close(process, hwnd)
    finally:
        if process is not None and process.poll() is None:
            # /T: the app's helper processes go too.
            dock.subprocess.run(["taskkill", "/T", "/F", "/PID", str(process.pid)],
                                capture_output=True)
            process.wait()


def main():
    sys.stdout.reconfigure(line_buffering=True)
    if not EXE.is_file():
        print(f"FAIL: {EXE} is missing; run cargo build --release")
        return 1
    scratch = Path(tempfile.mkdtemp(prefix="cat-plugin-player-e2e-layout-history-"))
    saved = scratch / "saved"
    if DATA.exists():
        shutil.copytree(DATA, saved, symlinks=True)
    print(f"copied {DATA} to {saved}")
    try:
        error = run()
    finally:
        differences = dock.put_back(saved, scratch / "after")
    if differences:
        print(f"FAIL: {DATA} differs from the copy in {saved}: {differences}")
        return 1
    print(f"{DATA} is back, equal to the copy")
    shutil.rmtree(scratch)
    if error:
        print(f"FAIL: {error}")
        return 1
    print("PASS")
    return 0


if __name__ == "__main__":
    sys.exit(main())
