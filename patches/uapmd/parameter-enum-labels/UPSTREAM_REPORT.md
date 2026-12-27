# Collect CLAP enumeration labels on demand

Unsent report. Tested against UAPMD `421d850a58356ca24a50588f7e870b13533704ab`.

`PluginInstanceCLAP::ParameterSupport::populateParameterList` calls `value_to_text`
at 5 or more values for every parameter flagged `CLAP_PARAM_IS_STEPPED` or
`CLAP_PARAM_IS_ENUM`, doubling the probes until labels repeat. The whole scan runs
on the main thread, whether or not the host ever reads `PluginParameter::enums()`.

With Six Sines (2554 parameters, 692 of them stepped or enum) this is 8725 calls and
about 2.4 seconds, over 99% of the listing. `get_info` for all parameters takes less
than a millisecond. The host UI is frozen meanwhile.

Our local composition removes the scan, because our host only formats single values
through `valueToString`. That is not a proposal to drop the labels: hosts that show
them in a list need them. Consider filling `enums()` per parameter on first access.
