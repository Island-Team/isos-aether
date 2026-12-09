#include "isos_node_v1.hpp"

struct Observation {
  std::string json;
  static constexpr isos::eos::Datatype datatype{"__DATATYPE__", "0.2",
                                                "Canonical EOS arm status", "", 16384};

  static std::optional<Observation> decode_json(std::string_view text) {
    // The EOS owner validates the canonical schema before delivering this payload.
    isos::eos::detail::JsonReader reader(text);
    if (!reader.object([&](std::string_view) { return reader.value().has_value(); }) ||
        !reader.finished()) {
      return std::nullopt;
    }
    return Observation{std::string(text)};
  }
};

struct Witness {
  Observation observation;
  static constexpr isos::eos::Datatype datatype{
      "__NAMESPACE__.__NODE_GROUP__.arm_witness@v0.1", "0.1",
      "Exact observation received by the C++ callback", R"(__WITNESS_SCHEMA__)", 4096};

  std::string encode_json() const { return "{\"observation\":" + observation.json + "}"; }
};

class StatusWitness : public isos::eos::SoftwareNode {
 public:
  StatusWitness(std::string_view, isos::eos::Host host) : SoftwareNode(host) {}

  static isos::eos::Declaration declaration() {
    return {"software",
            "__NODE_GROUP__",
            "__NODE_NAME__",
            "Witness a delivered arm observation",
            {observation_.declaration()},
            {witness_.declaration()}};
  }

  std::int32_t input(std::string_view envelope) {
    auto observation = observation_.decode(envelope);
    if (!observation) return -1;
    return host_.emit(witness_, Witness{std::move(*observation)});
  }

 private:
  static constexpr isos::eos::Input<Observation> observation_{
      "observation", "Admitted pool observation", isos::eos::DataClass::Observation};
  static constexpr isos::eos::Output<Witness> witness_{"witness", "Exact arm observation"};
};

ISOS_EOS_NATIVE_NODE(StatusWitness)
