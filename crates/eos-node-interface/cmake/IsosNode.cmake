# Compile one declaration into a native C ABI module and a build-time exporter.
function(isos_add_eos_node target source)
  add_library(${target} MODULE "${source}")
  add_executable(${target}_inventory "${source}")
  foreach(artifact IN ITEMS ${target} ${target}_inventory)
    target_compile_features(${artifact} PRIVATE cxx_std_17)
    target_include_directories(${artifact} PRIVATE "${CMAKE_CURRENT_FUNCTION_LIST_DIR}")
    if(ISOS_GENERATED_CONTRACTS_DIR)
      target_include_directories(${artifact} PRIVATE "${ISOS_GENERATED_CONTRACTS_DIR}")
    endif()
  endforeach()
  target_compile_definitions(${target}_inventory PRIVATE ISOS_NODE_EXPORT_INVENTORY)
  set_target_properties(${target} PROPERTIES
    CXX_VISIBILITY_PRESET hidden VISIBILITY_INLINES_HIDDEN YES
    PREFIX "" LIBRARY_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/artifacts")
  set_target_properties(${target}_inventory PROPERTIES
    RUNTIME_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/artifacts")
endfunction()
