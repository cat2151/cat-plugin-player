"""Exercise the installed Windows Niner CLAP through the player shim."""
import argparse
import ctypes as c
from ctypes import wintypes as w
import faulthandler
import os
from pathlib import Path
import time


def bind(library, name, result_type, *argument_types):
    function = getattr(library, name)
    function.argtypes = argument_types
    function.restype = result_type
    return function


def check_timer_budget(user32, pump_frame, child):
    """A frame must yield with more editor timer messages still queued."""
    timer = 0x0113  # WM_TIMER
    probe_id = 60000
    comctl32 = c.WinDLL("comctl32")
    callback_type = c.WINFUNCTYPE(
        c.c_ssize_t, w.HWND, w.UINT, w.WPARAM, w.LPARAM, c.c_size_t, c.c_size_t
    )
    subclass = bind(comctl32, "SetWindowSubclass", w.BOOL,
                    w.HWND, callback_type, c.c_size_t, c.c_size_t)
    remove = bind(comctl32, "RemoveWindowSubclass", w.BOOL,
                  w.HWND, callback_type, c.c_size_t)
    forward = bind(comctl32, "DefSubclassProc", c.c_ssize_t,
                   w.HWND, w.UINT, w.WPARAM, w.LPARAM)
    post = bind(user32, "PostMessageW", w.BOOL, w.HWND, w.UINT, w.WPARAM, w.LPARAM)
    handled = []

    @callback_type
    def track(hwnd, message, wparam, lparam, _id, _data):
        if message == timer and wparam == probe_id:
            handled.append(wparam)
            return 0
        return forward(hwnd, message, wparam, lparam)

    assert subclass(child, track, 1, 0)
    try:
        assert post(child, timer, probe_id, 0) and post(child, timer, probe_id, 0)
        pump_frame()
        assert len(handled) == 1, f"Frame dispatched {len(handled)} queued timer messages"
        pump_frame()
        assert len(handled) == 2, "Next frame did not dispatch the remaining timer"
    finally:
        assert remove(child, track, 1)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    default_plugin = Path(os.environ["CommonProgramFiles"]) / "CLAP/niner.clap"
    parser.add_argument("--plugin", type=Path, default=default_plugin)
    args = parser.parse_args()
    assert args.plugin.is_file(), f"Niner CLAP not found: {args.plugin}"
    root = Path(__file__).resolve().parents[1]
    dll = c.CDLL(str(root / "target/shim/out/uapmd_shim.dll"))
    user32 = c.WinDLL("user32")
    handle, integer = c.c_void_p, c.c_int32
    wake_type = c.CFUNCTYPE(None, handle)
    done_type = c.CFUNCTYPE(None, handle, integer, c.c_char_p)
    create = bind(dll, "uh_create", handle, wake_type, handle)
    destroy = bind(dll, "uh_destroy", None, handle)
    pump = bind(dll, "uh_pump_startup", None, handle)
    pump_frame = bind(dll, "uh_pump", None, handle)
    restore = bind(dll, "uh_restore_plugin", integer, handle, *([c.c_char_p] * 5))
    create_instance = bind(dll, "uh_instance_create", None, handle, integer,
                           c.c_uint32, c.c_uint32, done_type, handle)
    destroy_instance = bind(dll, "uh_instance_destroy", None, handle, integer)
    show = bind(dll, "uh_ui_show", integer, handle, integer)
    hide = bind(dll, "uh_ui_hide", None, handle, integer)
    visible = bind(dll, "uh_ui_is_visible", integer, handle, integer)
    find_window = bind(user32, "FindWindowExW", handle, handle, handle, c.c_wchar_p, c.c_wchar_p)
    window_owner = bind(user32, "GetWindowThreadProcessId", c.c_ulong, handle, c.POINTER(c.c_ulong))
    get_child = bind(user32, "GetWindow", handle, handle, c.c_uint)
    is_window = bind(user32, "IsWindow", c.c_int, handle)
    is_visible = bind(user32, "IsWindowVisible", c.c_int, handle)
    send_message = bind(user32, "SendMessageW", c.c_ssize_t, handle, c.c_uint, c.c_size_t, c.c_ssize_t)

    wake = wake_type(lambda _: None)
    results = []
    done = done_type(lambda _, instance, error: results.append((instance, error)))

    def instantiate():
        results.clear()
        create_instance(host, index, 48000, 512, done, None)
        while not results:
            pump(host)
            time.sleep(0.01)
        instance, error = results[0]
        assert instance >= 0, error
        return instance

    def show_editor(instance):
        result = show(host, instance)
        assert result == 0, f"uh_ui_show returned {result}"
        parent = None
        owner = c.c_ulong()
        while True:
            parent = find_window(None, parent, "RemidyContainerWindow", "Niner (CLAP)")
            assert parent, "Niner editor container not found"
            window_owner(parent, c.byref(owner))
            if owner.value == os.getpid():
                break
        child = get_child(parent, 5)  # GW_CHILD
        assert child, "Niner editor child not found"
        deadline = time.monotonic() + 0.5
        while time.monotonic() < deadline:
            pump(host)
            assert visible(host, instance) and is_visible(child), "Niner editor disappeared"
            time.sleep(0.01)
        return parent, child

    # Bound hangs in both native window callbacks and teardown.
    faulthandler.dump_traceback_later(25, exit=True)
    host = create(wake, None)
    assert host
    try:
        index = restore(host, b"CLAP", b"com.hyperfocusdsp.niner", b"Niner",
                        b"Hyperfocus DSP", str(args.plugin.resolve()).encode("utf-8"))
        assert index >= 0, "Niner registration failed"
        instance = instantiate()
        _, child = show_editor(instance)
        check_timer_budget(user32, lambda: pump_frame(host), child)
        hide(host, instance)
        assert not visible(host, instance)
        parent, _ = show_editor(instance)
        send_message(parent, 0x0010, 0, 0)  # WM_CLOSE
        assert not visible(host, instance)
        parent, child = show_editor(instance)
        hide(host, instance)
        destroy_instance(host, instance)
        assert not is_window(parent) and not is_window(child)
        pump(host)
        parent, child = show_editor(instantiate())
    finally:
        destroy(host)
    assert not is_window(parent) and not is_window(child)
    faulthandler.cancel_dump_traceback_later()
    print("Niner: show / timer budget / hide / close / reopen / removal / shutdown passed")


if __name__ == "__main__":
    main()
