// Test-only silent instrument with one continuous, one stepped and one enum parameter.
#include <clap/clap.h>
#include <cstdint>
#include <cstdio>
#include <cstring>

static uint64_t text_reads{};
extern "C" CLAP_EXPORT uint64_t labels_fixture_text_reads() { return text_reads; }

static const char* features[]{CLAP_PLUGIN_FEATURE_INSTRUMENT, nullptr};
static const clap_plugin_descriptor_t descriptor{
    CLAP_VERSION, "cat.test.labels", "Labels fixture", "cat test", "", "", "", "1", "", features};

static const void* extension(const clap_plugin_t*, const char* id) {
    static const clap_plugin_audio_ports_t audio{
        [](const clap_plugin_t*, bool input) -> uint32_t { return input ? 0 : 1; },
        [](const clap_plugin_t*, uint32_t i, bool input, clap_audio_port_info_t* info) {
            if (i || input) return false;
            *info = {}; info->channel_count = 2; info->flags = CLAP_AUDIO_PORT_IS_MAIN;
            info->port_type = CLAP_PORT_STEREO; info->in_place_pair = CLAP_INVALID_ID; return true;
        }};
    static const clap_plugin_params_t params{
        [](const clap_plugin_t*) -> uint32_t { return 3; },
        [](const clap_plugin_t*, uint32_t i, clap_param_info_t* info) {
            if (i >= 3) return false;
            *info = {}; info->id = 11 + i; info->max_value = i ? 4 : 1;
            info->flags = CLAP_PARAM_IS_AUTOMATABLE;
            if (i) info->flags |= CLAP_PARAM_IS_STEPPED;
            if (i == 2) info->flags |= CLAP_PARAM_IS_ENUM;
            std::snprintf(info->name, sizeof(info->name), "Parameter %u", i); return true;
        },
        [](const clap_plugin_t*, clap_id, double* value) { *value = 0; return true; },
        [](const clap_plugin_t*, clap_id id, double value, char* text, uint32_t size) {
            ++text_reads;
            std::snprintf(text, size, "label %u/%.2f", id, value); return true;
        },
        [](const clap_plugin_t*, clap_id, const char*, double*) { return false; },
        [](const clap_plugin_t*, const clap_input_events_t*, const clap_output_events_t*) {}};
    if (!std::strcmp(id, CLAP_EXT_AUDIO_PORTS)) return &audio;
    if (!std::strcmp(id, CLAP_EXT_PARAMS)) return &params;
    return nullptr;
}

static const clap_plugin_t* create(const clap_plugin_factory_t*, const clap_host_t*, const char* id) {
    if (std::strcmp(id, descriptor.id)) return nullptr;
    return new clap_plugin_t{&descriptor, nullptr, [](const clap_plugin_t*) { return true; },
        [](const clap_plugin_t* p) { delete p; },
        [](const clap_plugin_t*, double, uint32_t, uint32_t) { return true; },
        [](const clap_plugin_t*) {}, [](const clap_plugin_t*) { return true; },
        [](const clap_plugin_t*) {}, [](const clap_plugin_t*) {},
        [](const clap_plugin_t*, const clap_process_t*) -> clap_process_status { return CLAP_PROCESS_CONTINUE; },
        extension, [](const clap_plugin_t*) {}};
}
static const clap_plugin_factory_t factory{
    [](const clap_plugin_factory_t*) -> uint32_t { return 1; },
    [](const clap_plugin_factory_t*, uint32_t i) { return i ? nullptr : &descriptor; }, create};
extern "C" CLAP_EXPORT const clap_plugin_entry_t clap_entry{
    CLAP_VERSION, [](const char*) { return true; }, [] {},
    [](const char* id) -> const void* { return !std::strcmp(id, CLAP_PLUGIN_FACTORY_ID) ? &factory : nullptr; }};
