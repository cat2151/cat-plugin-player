"""Choose a layout preset from the list the command palette opens, and leave one with Esc.

The data dir is copied, used and put back as in `e2e_dock.py`.
1. The app opens on the first layout (no layout file before the start).
2. Ctrl+Shift+P, `layout preset`, Enter opens the list in an OS window of the app owned by
   the main window. ↓ twice (the first layout, Library only) previews Library only, but the
   file keeps the first layout; Esc closes the list and the file is as before.
3. The palette again, ↓ twice and Enter: the list closes and the file's `[root]` is Library only.
4. After the app has closed and started again, the file still holds Library only.
Keys go through SendInput to the window brought to the front, so run it alone:
python ~/.claude/tools/window_lock.py python scripts/e2e_layout_preset.py
"""

import shutil
import sys
import tempfile
import time
from pathlib import Path

import e2e_dock as dock
import e2e_layout_history as keys
from e2e_dock import DATA, EXE, LAYOUT, TITLE, VIEWS, close, read_layout, root_views, start
from e2e_dock import wait_for

LIST_TITLES = {"Layout presets", "レイアウトプリセット"}
VK_ESCAPE = 0x1B
# Longer than the 500 ms poll that writes the layout, so that a preview written would show.
POLL = 1.5


def list_window(pid):
    return dock.find(pid, lambda t: t in LIST_TITLES)


def open_list(process, hwnd, step):
    """The palette opens the list, and ↓ twice previews Library only; returns an error or None."""
    pid = process.pid
    if not keys.front(hwnd):
        return f"{step}: the main window does not come to the front"
    keys.tap(ord("P"), keys.VK_CONTROL, keys.VK_SHIFT)
    keys.type_text("layout preset")
    keys.tap(keys.VK_RETURN)
    if not wait_for(lambda: list_window(pid), 5.0):
        titles = [t for _, t in dock.windows(pid)]
        return f"{step}: no list window after the palette; windows {titles}"
    window = list_window(pid)
    if not wait_for(lambda: keys.user32.GetWindow(window, keys.GW_OWNER) == hwnd, 2.0):
        return f"{step}: the main window does not own the list window"
    if keys.user32.GetForegroundWindow() != window and not keys.front(window):
        return f"{step}: the list window does not come to the front"
    keys.tap(keys.VK_DOWN)
    keys.tap(keys.VK_DOWN)
    return None


def leave(process, hwnd, before):
    """Step 2; returns an error or None."""
    error = open_list(process, hwnd, 2)
    if error:
        return error
    time.sleep(POLL)
    if dock.read_text() != before:
        return f"2: the preview was written while the list was open:\n{dock.read_text()}"
    keys.tap(VK_ESCAPE)
    if not wait_for(lambda: list_window(process.pid) is None, 3.0):
        return "2: Esc did not close the list window"
    time.sleep(POLL)
    if dock.read_text() != before:
        return f"2: after Esc the file is\n{dock.read_text()}\nnot\n{before}"
    print("2: palette -> list owned by the main window, down x2 -> file unchanged, Esc -> as before")
    return None


def choose(process, hwnd):
    """Step 3; returns an error or None."""
    error = open_list(process, hwnd, 3)
    if error:
        return error
    keys.tap(keys.VK_RETURN)
    if not wait_for(lambda: list_window(process.pid) is None, 3.0):
        return "3: Enter did not close the list window"
    if not wait_for(lambda: root_views(read_layout()) == ["library"], 3.0):
        return f"3: after Enter the file is {read_layout()}"
    print(f"3: palette, down x2, Enter -> [root] {root_views(read_layout())}")
    return None


def run():
    """Steps 1 to 4 with the app started twice; returns an error or None."""
    LAYOUT.unlink(missing_ok=True)
    process = None
    try:
        process, hwnd = start()
        if hwnd is None:
            return f"no '{TITLE}' window (exit code {process.poll()})"
        if not wait_for(lambda: sorted(root_views(read_layout())) == sorted(VIEWS), 5.0):
            return f"1: at start the file is {read_layout()}"
        time.sleep(POLL)
        before = dock.read_text()
        print(f"1: opened on the first layout {root_views(read_layout())}")
        error = leave(process, hwnd, before) or choose(process, hwnd) or close(process, hwnd)
        if error:
            return error
        left = dock.read_text()
        process, hwnd = start()
        if hwnd is None:
            return f"no '{TITLE}' window at the restart (exit code {process.poll()})"
        time.sleep(POLL)
        text = dock.read_text()
        if text != left or root_views(read_layout()) != ["library"]:
            return f"4: the layout after the restart is\n{text}\nnot\n{left}"
        print(f"4: restart -> the same file, [root] {root_views(read_layout())}")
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
    scratch = Path(tempfile.mkdtemp(prefix="cat-plugin-player-e2e-layout-preset-"))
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
