cmake_minimum_required(VERSION 3.22)
project(IsOS VERSION 0.2.2 LANGUAGES NONE)

# Development build convenience only. Product installation is owned by install.sh.
option(ISLAND_BUILD_EOS "Build the EOS Rust v2 runtime" ON)
option(ISLAND_BUILD_EI "Build the EI Python distribution" ON)
option(ISLAND_BUILD_ISOSUI "Build the IsOS UI" OFF)
option(ISLAND_BUILD_TESTS "Register repository build tests" OFF)

if(ISLAND_BUILD_TESTS)
  enable_testing()
  find_program(ISLAND_CARGO_TEST_EXECUTABLE NAMES cargo
    HINTS "$ENV{HOME}/.cargo/bin" REQUIRED)
  add_test(NAME eos_runtime
    COMMAND "${ISLAND_CARGO_TEST_EXECUTABLE}" test --locked
      -p eos-runtime --all-targets -- --test-threads=1)
  set_tests_properties(eos_runtime PROPERTIES
    WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}")
endif()

if(ISLAND_BUILD_EOS)
  find_program(ISLAND_CARGO_EXECUTABLE NAMES cargo
    HINTS "$ENV{HOME}/.cargo/bin" REQUIRED)
  add_custom_target(eos_rust ALL
    COMMAND "${ISLAND_CARGO_EXECUTABLE}" build --locked --release --workspace
    WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}"
    COMMENT "Building the IsOS Rust workspace"
    USES_TERMINAL VERBATIM)
endif()

if(ISLAND_BUILD_EI)
  add_custom_target(ei_dist
    COMMAND "${CMAKE_SOURCE_DIR}/scripts/ei/platform/dispatch.sh" build
    WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}/ei"
    COMMENT "Building the EI distribution"
    USES_TERMINAL VERBATIM)
endif()

if(ISLAND_BUILD_ISOSUI)
  find_program(ISLAND_NPM_EXECUTABLE NAMES npm REQUIRED)
  add_custom_target(isosui
    COMMAND "${ISLAND_NPM_EXECUTABLE}" run build
    WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}/ui"
    COMMENT "Building both IsOS UI clients"
    USES_TERMINAL VERBATIM)
endif()

set(ISLAND_CONTRACT_PYTHON "${CMAKE_SOURCE_DIR}/ei/.venv/bin/python"
  CACHE FILEPATH "Python interpreter with the EOS contract generation dependencies")
set(contract_proto_root "${CMAKE_SOURCE_DIR}/contract/proto")
set(contract_output "${CMAKE_CURRENT_BINARY_DIR}/contracts")
set(contract_schema_output "${CMAKE_SOURCE_DIR}/data/generated/contracts/installer/schemas")
file(GLOB_RECURSE contract_proto_sources CONFIGURE_DEPENDS
  "${contract_proto_root}/*.proto")

add_custom_target(contract_proto
  COMMAND "${CMAKE_COMMAND}" -E make_directory "${contract_output}"
  COMMAND protoc --experimental_allow_proto3_optional
    "--proto_path=${contract_proto_root}" --include_imports
    "--descriptor_set_out=${contract_output}/sources.pb" ${contract_proto_sources}
  COMMENT "Compile the authored Protobuf sources into a descriptor set"
  VERBATIM)

add_custom_target(contract_schemas
  COMMAND node "${CMAKE_SOURCE_DIR}/scripts/generate_client_contracts.mjs"
  COMMAND "${ISLAND_CONTRACT_PYTHON}" "${CMAKE_SOURCE_DIR}/scripts/generate_eos_contracts.py"
    --proto-root "${contract_proto_root}" --output "${contract_schema_output}"
  COMMAND "${ISLAND_CONTRACT_PYTHON}" "${CMAKE_SOURCE_DIR}/scripts/generate_north_http_openapi.py"
    --proto-root "${contract_proto_root}" --runtime-root "${contract_schema_output}"
    --output "${contract_schema_output}/north-http.openapi.json"
  COMMENT "Generate EOS and client JSON Schemas and HTTP OpenAPI for installation"
  VERBATIM)
