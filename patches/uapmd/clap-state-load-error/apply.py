"""Generate the state-load repair after clap-note-dialect, without editing inputs."""
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
NAME = "PluginInstanceCLAP.States.cpp"
SET_STATE = '''    void PluginInstanceCLAP::PluginStatesCLAP::setState(std::vector<uint8_t> &state,
                                                        PluginStateSupport::StateContextType stateContextType,
                                                        bool includeUiState) {
        if (!owner->plugin)
            return;
        EventLoop::runTaskOnMainThread([&] {
            ClapStreamReadContext context{&state, 0};
            clap_istream_t stream;
            stream.ctx = &context;
            stream.read = remidy_clap_stream_read;
            if (state_context_ext) {
                const auto rawPlugin = owner->plugin->clapPlugin();
                if (!state_context_ext->load(rawPlugin, &stream, remidyContextTypeToCLAPContextType(stateContextType)))
                    std::cerr << "PluginStatesCLAP::setState(): failed to load state (with context)" << std::endl;
            } else if (owner->plugin->canUseState()) {
                if (!owner->plugin->stateLoad(&stream))
                    std::cerr << "PluginStatesCLAP::setState(): failed to load state" << std::endl;
            }
        });
    }'''
HELPER = '''    // Private implementation only: caller is already on the main thread.
    static std::string loadClapState(CLAPPluginProxy* plugin,
                                     clap_plugin_state_context_t* extension,
                                     std::vector<uint8_t>& state,
                                     PluginStateSupport::StateContextType type) {
        if (!plugin) return "CLAP state load: owner or plugin missing";
        ClapStreamReadContext context{&state, 0};
        clap_istream_t stream{&context, remidy_clap_stream_read};
        if (extension) {
            if (!extension->load) return "CLAP state load: context load missing";
            if (!extension->load(plugin->clapPlugin(), &stream, remidyContextTypeToCLAPContextType(type)))
                return "CLAP state load rejected (with context)";
        } else {
            if (!plugin->canUseState()) return "CLAP state load: state extension missing";
            // Proxy::stateLoad is noexcept: call the extension on this main
            // thread so a plugin exception reaches the queued error boundary.
            const auto raw = plugin->clapPlugin();
            const auto normal = static_cast<const clap_plugin_state_t*>(raw->get_extension(raw, CLAP_EXT_STATE));
            if (!normal || !normal->load) return "CLAP state load: state extension missing";
            if (!normal->load(raw, &stream)) return "CLAP state load rejected";
        }
        return "";
    }

'''


def generate(upstream, note_input, output):
    upstream, note_input, output = map(lambda p: Path(p).resolve(), (upstream, note_input, output))
    current = upstream / NAME
    try:
        if output == upstream or upstream in output.parents or output == note_input or note_input in output.parents:
            raise ValueError("output must be outside dependency checkout and note input")
        original = current.read_text(encoding="utf-8")
        current = note_input / NAME
        text = current.read_text(encoding="utf-8")
        expected = original.replace('#include "PluginFormatCLAP.hpp"',
                                    f'#include "{(note_input / "PluginFormatCLAP.hpp").as_posix()}"')
        if text != expected or not (note_input / "PluginFormatCLAP.hpp").is_file():
            raise ValueError("expected unchanged note-generated state source and generated header")
        current = upstream / NAME

        def once(text, old, new):
            if text.count(old) != 1:
                raise ValueError(f"expected exactly one anchor: {old!r}")
            return text.replace(old, new)

        signature = SET_STATE.splitlines()[0]
        if text.count(signature) != 1:
            raise ValueError("expected exactly one setState definition")
        start = text.index(signature)
        end = text.index('\n    }\n', start) + len('\n    }')
        code = '\n'.join(line for line in text[start:end].splitlines()
                         if line.strip() and not line.lstrip().startswith("//"))
        if code != SET_STATE:
            raise ValueError("unexpected upstream setState implementation")
        text = text[:start] + HELPER + '''    void PluginInstanceCLAP::PluginStatesCLAP::setState(std::vector<uint8_t>& state,
            PluginStateSupport::StateContextType stateContextType, bool includeUiState) {
        EventLoop::runTaskOnMainThread([&] {
            try {
                const auto error = loadClapState(owner ? owner->plugin.get() : nullptr,
                                                state_context_ext, state, stateContextType);
                if (!error.empty()) std::cerr << error << std::endl;
            } catch (const std::exception& error) {
                std::cerr << "CLAP state load: " << error.what() << std::endl;
            } catch (...) {
                std::cerr << "CLAP state load: unknown exception" << std::endl;
            }
        });
    }''' + text[end:]
        text = once(text, '#include <vector>', '#include <vector>\n#include <exception>')
        text = once(text, '        : owner(owner) {\n        if (!owner->plugin)',
                    '        : owner(owner), state_context_ext(nullptr) {\n        if (!owner || !owner->plugin)')
        old = '                                   setState(state, stateContextType, includeUiState);\n                                   finish("");'
        text = once(text, old, '''                                   std::string error;
                                   try {
                                       error = loadClapState(owner ? owner->plugin.get() : nullptr,
                                                             state_context_ext, state, stateContextType);
                                   } catch (const std::exception& exception) {
                                       error = std::string("CLAP state load: ") + exception.what();
                                   } catch (...) {
                                       error = "CLAP state load: unknown exception";
                                   }
                                   finish(std::move(error));''')
        output.mkdir(parents=True, exist_ok=True)
        path = output / NAME
        if not path.exists() or path.read_text(encoding="utf-8") != text:
            path.write_text(text, encoding="utf-8", newline="\n")
        return path
    except (OSError, ValueError) as error:
        revision = subprocess.run(["git", "-C", str(upstream), "rev-parse", "HEAD"],
                                  capture_output=True, text=True).stdout.strip() or "unknown"
        raise RuntimeError(f"[clap-state-load-error] NOT applied; target: {current}; condition: {error}; "
                           f"UAPMD revision: {revision}; instructions: {HERE / 'README.md'}") from error


if __name__ == "__main__":
    try:
        print(generate(*sys.argv[1:]))
    except (RuntimeError, ValueError) as error:
        sys.exit(str(error))
