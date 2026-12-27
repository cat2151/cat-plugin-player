# Parameter enum labels

## Cause and scope

Verified UAPMD revision: `56037f6a55bfe25cd499bc1fc7a689055bd8f7f0`.
While listing a CLAP plugin's parameters, remidy formats text for every stepped or
enum parameter at 5 or more values, doubling the probes until labels repeat, to fill
`PluginParameter::enums()`. The listing runs on the main thread. Six Sines has 692
such parameters, and their 8,725 texts take 99% of its 2.4 second listing.

Nothing linked into this shim reads those labels: `shim/` never calls `enums()` or
`parameterMetadataList()`, and its displayed text comes from `uh_parameter_text`,
which asks the plugin through `valueToString`. Remove only the label scan. Names,
ranges, flags and the discrete classification that makes such parameters ineligible
for automation stay, as does the VST3 listing. `enums()` is empty for CLAP.
See [ADR 0050](../../../docs/adr/0050-parameter-listing-without-labels.md).

## Application and failure

CMake composes this repair after parameter-automation. It regenerates that repair's
expected input and rejects any changed upstream or composed input, then replaces
exactly one remidy source with
`target/shim/generated/parameter-enum-labels/PluginInstanceCLAP.Parameters.cpp`.
Neither the dependency checkout nor existing repairs are rewritten. Reclone and
existing caches use the same CMake include and cargo source watch; unchanged
generation preserves output timestamps.

On failure, diagnostics identify the repair, target, condition, UAPMD revision and
this document. Compare the `isEnum` block of `populateParameterList` with the one
`apply.py` expects; do not relax validation, skip the repair or reuse an old DLL.

Remove this directory, its `shared/host.cmake` include and its `shared/build.rs`
watch together once upstream collects labels lazily or optionally, after the checks
below pass on that revision. Also remove it, or collect the labels on first use,
before adding a reader of `enums()` or `parameterMetadataList().namedValues`.

## Verification

From the project root, serially:

```text
python -B patches/uapmd/parameter-enum-labels/test_apply.py
cmake --build target/shim --config Release --target uapmd_shim parameter_labels_fixture
python -B patches/uapmd/parameter-enum-labels/test_abi.py target/shim/out/uapmd_shim.dll target/shim/Release/parameter_labels_fixture.clap
```

The ABI test counts the texts a fixture is asked for: none while listing and
preparing, one per explicit request, with stepped and enum parameters still not
eligible. Without the repair it fails on the first count. This is existing-cache
verification, not a fresh-environment build.

## Author reporting

Status: **未報告**. [UPSTREAM_REPORT.md](UPSTREAM_REPORT.md) is an unsent draft.
