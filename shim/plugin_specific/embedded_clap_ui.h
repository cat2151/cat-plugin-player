#pragma once

#if defined(_WIN32)
#include <Windows.h>
#include <string_view>

namespace uh {

inline bool isNinerClap(std::string_view format, std::string_view id) {
    return format == "CLAP" && id == "com.hyperfocusdsp.niner";
}

// These editors embed a visible child in set_parent() and return false from gui.show().
inline bool embeddedClapEditorVisible(std::string_view format, std::string_view id,
                                      HWND parent) {
    if (format != "CLAP" || (id != "audio.mikey.Shu" && !isNinerClap(format, id)) ||
        !IsWindowVisible(parent))
        return false;
    for (HWND child = GetWindow(parent, GW_CHILD); child;
         child = GetWindow(child, GW_HWNDNEXT)) {
        RECT bounds{};
        if (IsWindowVisible(child) && GetClientRect(child, &bounds) &&
            bounds.right > bounds.left && bounds.bottom > bounds.top)
            return true;
    }
    return false;
}

} // namespace uh
#endif
