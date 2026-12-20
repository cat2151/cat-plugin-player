"""Drive the dock through `layout-auto.toml` and watch the file and the OS windows.

The release exe reads and writes the author's data dir (`dirs::config_local_dir`, a Windows
known folder, does not follow a changed LOCALAPPDATA). So the dir is copied to a new temp dir
first, the layout file is removed to start from the first layout, and at the end (also on an
error) the dir the run left is moved into that temp dir, the copy is put back, and the two are
compared file by file.
1. At start the file holds the 4 views in `[root]` and no `[[window]]`.
2. The file is written with analysis in a `[[window]]`: an OS window `Analysis` owned by the
   main window shows within a second, and the file keeps that window.
3. WM_CLOSE to it closes it and `analysis` is back in `[root]`; the app keeps running.
4. After the app has closed and started again, it opens with the layout it was left with:
   the same text, no `Analysis` window.
Run after cargo build --release: python scripts/e2e_dock.py
"""

import ctypes
import ctypes.wintypes as wintypes
import filecmp
import os
import shutil
import subprocess
import sys
import tempfile
import time
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXE = ROOT / "target" / "release" / "cat-plugin-player.exe"
DATA = Path(os.environ["LOCALAPPDATA"]) / "cat-plugin-player"
LAYOUT = DATA / "layout-auto.toml"
TITLE = "cat plugin player"
FLOAT = "Analysis"
VIEWS = ["playback", "library", "routing", "analysis"]
FLOATING = """[root]
column = [
  { view = "playback" },
  { row = [{ view = "library" }, { view = "routing" }] },
]

[[window]]
view = "analysis"
"""
WINDOW_TIMEOUT = 60.0
EXIT_TIMEOUT = 30.0
WITHIN = 1.0
WM_CLOSE = 0x0010
GW_OWNER = 4

user32 = ctypes.WinDLL("user32", use_last_error=True)
ENUM_WINDOWS = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
user32.GetWindow.restype = wintypes.HWND
user32.GetWindow.argtypes = [wintypes.HWND, wintypes.UINT]


def windows(pid):
    """Visible top-level windows of `pid`, as (hwnd, title)."""
    found = []

    def visit(hwnd, _):
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(hwnd):
            title = ctypes.create_unicode_buffer(512)
            user32.GetWindowTextW(hwnd, title, 512)
            found.append((hwnd, title.value))
        return True

    user32.EnumWindows(ENUM_WINDOWS(visit), 0)
    return found


def find(pid, test):
    return next((h for h, t in windows(pid) if test(t)), None)


def main_window(pid):
    # The title names the instruments after the app's name.
    return find(pid, lambda t: t.startswith(TITLE))


def float_window(pid):
    return find(pid, lambda t: t == FLOAT)


def wait_for(test, timeout=5.0):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if test():
            return True
        time.sleep(0.05)
    return test()


def timed(test, timeout=WITHIN):
    """Seconds until `test` holds, or None after `timeout`."""
    start = time.monotonic()
    held = wait_for(test, timeout)
    took = time.monotonic() - start
    return took if held and took <= timeout else None


def read_text():
    try:
        return LAYOUT.read_text(encoding="utf-8")
    except OSError:
        return None


def read_layout():
    """The layout file as a table, or None while absent or broken."""
    text = read_text()
    try:
        return None if text is None else tomllib.loads(text)
    except tomllib.TOMLDecodeError:
        return None


def views(node):
    """The view names of a `[root]` or `[[window]]` table, in their order."""
    if not isinstance(node, dict):
        return []
    found = [node["view"]] if "view" in node else []
    for kind in ("row", "column", "tabs", "grid"):
        for child in node.get(kind, []):
            found += views(child)
    return found


def root_views(layout):
    return views((layout or {}).get("root", {}))


def window_views(layout):
    return [views(w) for w in (layout or {}).get("window", [])]


def start():
    """The process and its main window, or (process, None)."""
    process = subprocess.Popen([str(EXE)])
    deadline = time.monotonic() + WINDOW_TIMEOUT
    while time.monotonic() < deadline and process.poll() is None:
        hwnd = main_window(process.pid)
        if hwnd:
            return process, hwnd
        time.sleep(0.1)
    return process, None


def close(process, hwnd):
    """WM_CLOSE to the main window; returns an error or None."""
    user32.PostMessageW(hwnd, WM_CLOSE, 0, 0)
    try:
        code = process.wait(timeout=EXIT_TIMEOUT)
    except subprocess.TimeoutExpired:
        return f"still running {EXIT_TIMEOUT:.0f} s after WM_CLOSE"
    return None if code == 0 else f"exit code {code}"


def first_run(process, hwnd):
    """Steps 1 to 3; returns an error or None."""
    pid = process.pid
    if not wait_for(lambda: read_layout() is not None, 5.0):
        return f"1: no {LAYOUT} was written"
    layout = read_layout()
    if sorted(root_views(layout)) != sorted(VIEWS) or window_views(layout):
        return f"1: at start the layout is {layout}"
    print(f"1: views in [root] {root_views(layout)}, no [[window]]")
    LAYOUT.write_text(FLOATING, encoding="utf-8")
    took = timed(lambda: float_window(pid))
    if took is None:
        return f"2: no {FLOAT} window within a second of the edit"
    window = float_window(pid)
    if not wait_for(lambda: user32.GetWindow(window, GW_OWNER) == hwnd, WITHIN):
        return f"2: the main window does not own the {FLOAT} window"
    if not wait_for(lambda: window_views(read_layout()) == [["analysis"]], WITHIN):
        return f"2: the file does not hold the analysis window: {read_layout()}"
    print(f"2: edit -> {FLOAT} window after {took:.2f} s, owned by the main window")
    user32.PostMessageW(window, WM_CLOSE, 0, 0)
    if not wait_for(lambda: float_window(pid) is None, WITHIN):
        return f"3: WM_CLOSE did not close the {FLOAT} window"

    def docked():
        layout = read_layout()
        return "analysis" in root_views(layout) and not window_views(layout)

    took = timed(docked)
    if took is None:
        return f"3: analysis is not back in [root]: {read_layout()}"
    if process.poll() is not None or main_window(pid) is None:
        return f"3: WM_CLOSE to the {FLOAT} window closed the app"
    print(f"3: WM_CLOSE -> no {FLOAT} window, analysis in [root] after {took:.2f} s")
    return None


def second_run(process, left):
    """Step 4; returns an error or None."""
    time.sleep(1.5)
    text = read_text()
    if text != left:
        return f"4: the layout after the restart is\n{text}\nnot\n{left}"
    if float_window(process.pid):
        return f"4: an {FLOAT} window opened at the restart"
    print(f"4: restart -> the same layout, views {root_views(read_layout())}")
    return None


def same_tree(left, right):
    """Differences between two dirs, as relative paths; empty when equal."""
    found = []
    compare = filecmp.dircmp(left, right)
    found += [f"only in the copy: {n}" for n in compare.left_only]
    found += [f"only after the run: {n}" for n in compare.right_only]
    found += [f"cannot compare: {n}" for n in compare.funny_files + compare.common_funny]
    for name in compare.common_files:
        if not filecmp.cmp(Path(left) / name, Path(right) / name, shallow=False):
            found.append(f"differs: {name}")
    for name in compare.common_dirs:
        found += [f"{name}/{d}" for d in same_tree(Path(left) / name, Path(right) / name)]
    return found


def put_back(saved, after):
    """Moves the run's data dir to `after` and the copy `saved` back; returns differences."""
    if DATA.exists():
        shutil.move(DATA, after)
    if saved.exists():
        shutil.copytree(saved, DATA, symlinks=True)
        return same_tree(saved, DATA)
    # The dir was absent before the run and is again.
    return []


def run():
    """Steps 1 to 4 with the app started twice; returns an error or None."""
    LAYOUT.unlink(missing_ok=True)
    process = None
    try:
        process, hwnd = start()
        if hwnd is None:
            return f"no '{TITLE}' window (exit code {process.poll()})"
        error = first_run(process, hwnd) or close(process, hwnd)
        if error:
            return error
        left = read_text()
        process, hwnd = start()
        if hwnd is None:
            return f"no '{TITLE}' window at the restart (exit code {process.poll()})"
        return second_run(process, left) or close(process, hwnd)
    finally:
        if process is not None and process.poll() is None:
            # /T: the app's helper processes go too.
            subprocess.run(["taskkill", "/T", "/F", "/PID", str(process.pid)], capture_output=True)
            process.wait()


def main():
    # The app's own output goes to the same console.
    sys.stdout.reconfigure(line_buffering=True)
    if not EXE.is_file():
        print(f"FAIL: {EXE} is missing; run cargo build --release")
        return 1
    scratch = Path(tempfile.mkdtemp(prefix="cat-plugin-player-e2e-dock-"))
    saved = scratch / "saved"
    if DATA.exists():
        shutil.copytree(DATA, saved, symlinks=True)
    print(f"copied {DATA} to {saved}")
    try:
        error = run()
    finally:
        differences = put_back(saved, scratch / "after")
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
