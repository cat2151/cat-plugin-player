find_package(Python3 REQUIRED COMPONENTS Interpreter)
set(uh_labels_patch "${CMAKE_CURRENT_LIST_DIR}")
set(uh_labels_input "${CMAKE_CURRENT_BINARY_DIR}/generated/parameter-automation")
set(uh_labels_output "${CMAKE_CURRENT_BINARY_DIR}/generated/parameter-enum-labels")
set(uh_labels_source "${uh_labels_input}/clap/PluginInstanceCLAP.Parameters.cpp")
set_property(DIRECTORY APPEND PROPERTY CMAKE_CONFIGURE_DEPENDS
    "${uh_labels_patch}/apply.py" "${uh_labels_source}")
execute_process(COMMAND "${Python3_EXECUTABLE}" -B "${uh_labels_patch}/apply.py"
    "${UAPMD_DIR}/source/remidy/src"
    "${CMAKE_CURRENT_BINARY_DIR}/generated/clap-note-dialect"
    "${CMAKE_CURRENT_BINARY_DIR}/generated/clap-state-load-error"
    "${uh_labels_input}" "${uh_labels_output}"
    RESULT_VARIABLE uh_labels_result ERROR_VARIABLE uh_labels_error OUTPUT_QUIET)
if(NOT uh_labels_result EQUAL 0)
    message(FATAL_ERROR "${uh_labels_error}")
endif()
get_target_property(uh_labels_sources remidy SOURCES)
set(uh_labels_matches ${uh_labels_sources})
list(FILTER uh_labels_matches INCLUDE REGEX "(^|/)PluginInstanceCLAP\\.Parameters\\.cpp$")
if(NOT uh_labels_matches STREQUAL uh_labels_source)
    execute_process(COMMAND git -C "${UAPMD_DIR}" rev-parse HEAD
        OUTPUT_VARIABLE uh_labels_revision OUTPUT_STRIP_TRAILING_WHITESPACE ERROR_QUIET)
    if(NOT uh_labels_revision)
        set(uh_labels_revision "unknown")
    endif()
    message(FATAL_ERROR "[parameter-enum-labels] target: ${uh_labels_source}; expected it as the one remidy source, found '${uh_labels_matches}'; UAPMD revision: ${uh_labels_revision}; instructions: ${uh_labels_patch}/README.md")
endif()
list(REMOVE_ITEM uh_labels_sources "${uh_labels_source}")
list(APPEND uh_labels_sources "${uh_labels_output}/PluginInstanceCLAP.Parameters.cpp")
set_property(TARGET remidy PROPERTY SOURCES "${uh_labels_sources}")

get_target_property(uh_labels_includes remidy INCLUDE_DIRECTORIES)
add_library(parameter_labels_fixture MODULE EXCLUDE_FROM_ALL "${uh_labels_patch}/labels_fixture.cpp")
target_include_directories(parameter_labels_fixture PRIVATE ${uh_labels_includes})
set_target_properties(parameter_labels_fixture PROPERTIES PREFIX "" SUFFIX ".clap")
