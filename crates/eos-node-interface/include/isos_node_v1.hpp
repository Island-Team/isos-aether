#ifndef ISOS_NODE_V1_HPP
#define ISOS_NODE_V1_HPP

#include <charconv>
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <iostream>
#include <map>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <type_traits>
#include <variant>
#include <vector>

#include "isos_node_json.hpp"
#include "isos_node_v1.h"

namespace isos::eos {

namespace detail {

inline std::string quote(std::string_view value) {
  constexpr char hex[] = "0123456789abcdef";
  std::string result = "\"";
  for (unsigned char byte : value) {
    if (byte == '"' || byte == '\\') {
      result += '\\';
      result += static_cast<char>(byte);
    } else if (byte < 0x20) {
      result += "\\u00";
      result += hex[byte >> 4];
      result += hex[byte & 0xf];
    } else {
      result += static_cast<char>(byte);
    }
  }
  return result + '"';
}

inline std::string_view borrowed(const uint8_t* bytes, size_t length) {
  return length == 0 ? std::string_view{}
                     : std::string_view(reinterpret_cast<const char*>(bytes), length);
}

inline std::string encode_json(bool value) { return value ? "true" : "false"; }

inline std::string encode_json(const std::string& value) { return quote(value); }

inline std::string encode_json(const JsonNumber& number) {
  return std::visit(
      [](auto value) {
        constexpr bool floating_point = std::is_same_v<decltype(value), double>;
        if constexpr (floating_point) {
          if (!std::isfinite(value)) {
            throw std::invalid_argument("a JSON number must be finite");
          }
        }
        char bytes[32];
        const auto [end, error] = std::to_chars(bytes, bytes + sizeof(bytes), value);
        if (error != std::errc{}) {
          throw std::invalid_argument("could not encode JSON number");
        }
        std::string result(bytes, end);
        if constexpr (floating_point) {
          if (result.find_first_of(".eE") == std::string::npos) {
            result += ".0";
          }
        }
        return result;
      },
      number);
}

template <class Value>
auto encode_json(const Value& value) -> decltype(value.encode_json()) {
  return value.encode_json();
}

template <class Value>
std::string encode_json(const std::vector<Value>& values);

template <class Value>
std::string encode_json(const std::map<std::string, Value>& values);

template <class Value>
std::string encode_json(const JsonNullable<Value>& nullable) {
  return nullable.value ? encode_json(*nullable.value) : "null";
}

template <class Value>
std::string encode_json(const std::vector<Value>& values) {
  std::string result = "[";
  bool first = true;
  for (const auto& value : values) {
    if (!first) {
      result += ',';
    }
    first = false;
    result += encode_json(value);
  }
  return result + ']';
}

template <class Value>
void append_field(std::string& object, std::string_view key, const Value& value) {
  if (object.size() > 1) {
    object += ',';
  }
  object += quote(key);
  object += ':';
  object += encode_json(value);
}

template <class Value>
std::string encode_json(const std::map<std::string, Value>& values) {
  std::string result = "{";
  for (const auto& [key, value] : values) {
    append_field(result, key, value);
  }
  return result + '}';
}

}  // namespace detail

struct Datatype {
  std::string_view id;
  std::string_view version;
  std::string_view purpose;
  std::string_view schema_json;
  std::size_t max_payload_bytes;

  // An empty schema refers to an existing descriptor from the owner catalog.
  std::string descriptor() const {
    return "{\"id\":" + detail::quote(id) + ",\"version\":" + detail::quote(version) +
           ",\"purpose\":" + detail::quote(purpose) +
           ",\"codec\":\"json_v1\",\"media_type\":\"application/json\",\"schema\":" +
           std::string(schema_json) +
           ",\"max_payload_bytes\":" + std::to_string(max_payload_bytes) + "}";
  }
};

enum class DataClass { Event, Image, Observation };
enum class PortDirection { Input, Output };

struct Port {
  std::string_view name;
  Datatype datatype;
  std::string_view description;
  DataClass data_class = DataClass::Event;

  std::optional<PortDirection> direction = std::nullopt;

  std::string metadata(std::optional<PortDirection> placement = std::nullopt) const {
    if (placement && direction && placement != direction) {
      throw std::runtime_error("port declaration conflicts with its direction");
    }
    const auto role = placement ? placement : direction;
    std::string port_type;
    if (role) {
      port_type = *role == PortDirection::Input ? R"(,"port_type":"sub")" : R"(,"port_type":"pub")";
    }
    std::string_view class_name = "event";
    switch (data_class) {
      case DataClass::Event:
        break;
      case DataClass::Image:
        class_name = "image";
        break;
      case DataClass::Observation:
        class_name = "observation";
        break;
    }
    return "{\"name\":" + detail::quote(name) + port_type +
           ",\"data_type\":" + detail::quote(datatype.id) +
           ",\"description\":" + detail::quote(description.empty() ? name : description) +
           ",\"required\":true,\"cardinality\":\"one\",\"transport\":\"in_process\"" +
           ",\"data_class\":" + detail::quote(class_name) +
           ",\"delivery_mode\":\"event\",\"contract\":{\"owner\":\"eos\"" +
           ",\"id\":" + detail::quote(datatype.id) +
           ",\"version\":" + detail::quote(datatype.version) + "}}";
  }
};

template <class Payload>
struct Input {
  std::string_view name;
  std::string_view description = {};
  DataClass data_class = DataClass::Event;
  Port declaration() const {
    return {name, Payload::datatype, description, data_class, PortDirection::Input};
  }

  // Decode a generated payload into owned values. The owner continues to
  // validate delivery and the exact descriptor's schema constraints.
  template <class T = Payload>
  auto decode(std::string_view envelope) const -> decltype(T::decode_json(envelope)) {
    // The rest of a native input is routing metadata. Allow up to 64 KiB for
    // the envelope outside its descriptor-bounded payload.
    constexpr std::size_t max_metadata_bytes = 65536;
    const auto limit = T::datatype.max_payload_bytes;
    if (envelope.size() > limit && envelope.size() - limit > max_metadata_bytes) {
      return std::nullopt;
    }
    detail::JsonReader reader(envelope);
    std::optional<std::string> port;
    std::optional<std::string> target_port;
    std::optional<std::string_view> payload;
    const bool valid = reader.object([&](std::string_view key) {
      if (key == "port") return !port && reader.read(port);
      if (key == "target_port") return !target_port && reader.read(target_port);
      if (key == "payload") return !payload && (payload = reader.value()).has_value();
      return reader.value().has_value();
    });
    if (!valid || !reader.finished() || (!port && !target_port) || (port && *port != name) ||
        (target_port && *target_port != name) || !payload ||
        envelope.size() - payload->size() > max_metadata_bytes) {
      return std::nullopt;
    }
    return T::decode_json(*payload);
  }
};

template <class Payload>
struct Output {
  std::string_view name;
  std::string_view description = {};
  DataClass data_class = DataClass::Event;
  Port declaration() const {
    return {name, Payload::datatype, description, data_class, PortDirection::Output};
  }
};

class Host {
 public:
  explicit Host(const isos_node_host_v1& host) : host_(&host) {}

  // The owner validates payloads and copies these bytes synchronously.
  template <class Payload>
  std::int32_t emit(Output<Payload> port, const Payload& value) const {
    const auto payload = value.encode_json();
    if (payload.empty() || payload.size() > Payload::datatype.max_payload_bytes) {
      return -1;
    }
    const std::string envelope =
        "{\"port\":" + detail::quote(port.name) + ",\"payload\":" + std::string(payload) + "}";
    return host_->emit(host_->context, reinterpret_cast<const uint8_t*>(envelope.data()),
                       envelope.size());
  }

 private:
  const isos_node_host_v1* host_;
};

struct Declaration {
  std::string_view layer;
  std::string_view group;
  std::string_view name;
  std::string_view description;
  std::vector<Port> inputs;
  std::vector<Port> outputs;
  std::string_view settings_json = "[]";
};

// Optional lifecycle defaults for a synchronous software node.
class SoftwareNode {
 public:
  explicit SoftwareNode(Host host) : host_(host) {}
  std::int32_t start() { return 0; }
  std::int32_t health() { return 1; }
  std::int32_t stop() { return 0; }

 protected:
  Host host_;
};

namespace detail {

inline std::string ports(const std::vector<Port>& ports, PortDirection direction,
                         std::map<std::string_view, std::string>& datatypes) {
  std::string result = "[";
  for (const auto& port : ports) {
    if (!port.datatype.schema_json.empty()) {
      const auto descriptor = port.datatype.descriptor();
      const auto [entry, inserted] = datatypes.emplace(port.datatype.id, descriptor);
      if (!inserted && entry->second != descriptor) {
        throw std::runtime_error("conflicting payload descriptors");
      }
    }
    if (result.size() > 1) {
      result += ',';
    }
    result += port.metadata(direction);
  }
  return result + ']';
}

template <class Node>
int inventory() {
  try {
    const Declaration node = Node::declaration();
    std::map<std::string_view, std::string> datatypes;
    const auto inputs = ports(node.inputs, PortDirection::Input, datatypes);
    const auto outputs = ports(node.outputs, PortDirection::Output, datatypes);
    const auto id = "eos." + std::string(node.layer) + '.' + std::string(node.group) + '.' +
                    std::string(node.name) + "@v0.2";
    std::cout << "{\"format\":\"eos.sdk.inventory.v1\",\"nodes\":[{\"node_type\":{\"id\":"
              << quote(id) << ",\"core\":\"eos\",\"layer\":" << quote(node.layer)
              << ",\"group\":" << quote(node.group)
              << ",\"description\":" << quote(node.description)
              << ",\"kind\":\"software\",\"lifecycle\":\"internal\""
              << ",\"capabilities\":[\"eos_sdk_sync_v1\"],\"settings\":" << node.settings_json
              << ",\"inputs\":" << inputs << ",\"outputs\":" << outputs << "},\"data_types\":[";
    bool comma = false;
    for (const auto& entry : datatypes) {
      if (comma) {
        std::cout << ',';
      }
      std::cout << entry.second;
      comma = true;
    }
    std::cout << "]}]}\n" << std::flush;
    return std::cout ? 0 : 1;
  } catch (const std::exception& error) {
    std::cerr << error.what() << '\n';
    return 1;
  }
}

template <class Node>
class Native {
  static Node* instance(isos_node_handle* handle) { return reinterpret_cast<Node*>(handle); }

  template <class Call>
  static std::int32_t invoke(isos_node_handle* handle, Call callback) noexcept {
    if (!handle) {
      return -1;
    }
    try {
      return callback(*instance(handle));
    } catch (...) {
      return -1;
    }
  }

  static std::int32_t create(const uint8_t* bytes, size_t length, const isos_node_host_v1* host,
                             isos_node_handle** out) noexcept {
    if (!out) {
      return -1;
    }
    *out = nullptr;
    if (!host || host->abi_version != ISOS_NODE_ABI_VERSION ||
        host->struct_size < sizeof(isos_node_host_v1) || !host->emit || (!bytes && length)) {
      return -1;
    }
    try {
      *out = reinterpret_cast<isos_node_handle*>(new Node(borrowed(bytes, length), Host(*host)));
      return 0;
    } catch (...) {
      return -1;
    }
  }

  static std::int32_t start(isos_node_handle* handle) noexcept {
    return invoke(handle, [](Node& node) { return node.start(); });
  }
  static std::int32_t input(isos_node_handle* handle, const uint8_t* bytes,
                            size_t length) noexcept {
    if (!bytes && length) {
      return -1;
    }
    return invoke(handle, [&](Node& node) { return node.input(borrowed(bytes, length)); });
  }
  static std::int32_t health(isos_node_handle* handle) noexcept {
    return invoke(handle, [](Node& node) { return node.health(); });
  }
  static std::int32_t stop(isos_node_handle* handle) noexcept {
    return invoke(handle, [](Node& node) { return node.stop(); });
  }
  static void destroy(isos_node_handle* handle) noexcept {
    static_assert(std::is_nothrow_destructible_v<Node>);
    delete instance(handle);
  }

 public:
  static const isos_node_api_v1* api() noexcept {
    static const isos_node_api_v1 table = {ISOS_NODE_ABI_VERSION,
                                           sizeof(isos_node_api_v1),
                                           create,
                                           start,
                                           input,
                                           health,
                                           stop,
                                           destroy};
    return &table;
  }
};

}  // namespace detail
}  // namespace isos::eos

#ifdef ISOS_NODE_EXPORT_INVENTORY
#define ISOS_EOS_NATIVE_NODE(Node) \
  int main() { return ::isos::eos::detail::inventory<Node>(); }
#else
#define ISOS_EOS_NATIVE_NODE(Node)                                                           \
  extern "C" __attribute__((visibility("default"))) const isos_node_api_v1* isos_node_v1() { \
    return ::isos::eos::detail::Native<Node>::api();                                         \
  }
#endif

#endif
