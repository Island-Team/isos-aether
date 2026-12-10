// EOS native qualification fixture. The host authorizes and delivers the frame.
#include <openssl/sha.h>

#include "isos_node_v1.hpp"

struct Frame {
  std::string sample;
  std::uint64_t width;
  std::uint64_t height;
  std::string encoding;
  std::string data;
  static constexpr isos::eos::Datatype datatype{"image_frame@v0.2", "0.2",
                                                "Canonical EOS image frame", "", 20971520};

  static std::optional<Frame> decode_json(std::string_view text) {
    isos::eos::detail::JsonReader reader(text);
    std::optional<std::string_view> sample;
    std::optional<isos::eos::JsonNumber> width, height;
    std::optional<std::string> encoding, data;
    const bool valid = reader.object([&](std::string_view name) {
      if (name == "sample") return !sample && (sample = reader.value()).has_value();
      if (name == "width_px") return !width && reader.read<true>(width);
      if (name == "height_px") return !height && reader.read<true>(height);
      if (name == "encoding") return !encoding && reader.read(encoding);
      if (name == "data") return !data && reader.read(data);
      return false;
    });
    if (!valid || !reader.finished() || !sample || !width || !height || !encoding || !data) {
      return std::nullopt;
    }
    const auto* width_px = std::get_if<std::uint64_t>(&*width);
    const auto* height_px = std::get_if<std::uint64_t>(&*height);
    if (!width_px || !height_px) return std::nullopt;
    return Frame{std::string(*sample), *width_px, *height_px, std::move(*encoding),
                 std::move(*data)};
  }
};

struct Witness {
  Frame frame;
  static constexpr isos::eos::Datatype datatype{
      "__NAMESPACE__.pkg-island-mujoco-sim.frame_witness@v0.1", "0.1",
      "Metadata and encoded-content digest from the exact delivered image",
      R"({
        "type":"object",
        "additionalProperties":false,
        "required":["sample","width_px","height_px","encoding","data_sha256"],
        "properties":{
          "sample":{
            "type":"object","additionalProperties":false,
            "required":["sequence","source_time_ns","clock","frame_id"],
            "properties":{
              "sequence":{"type":"integer","minimum":0},
              "source_time_ns":{"type":"integer","minimum":0},
              "clock":{"type":"string","minLength":1,"maxLength":64},
              "frame_id":{"type":"string","minLength":1,"maxLength":128}
            }
          },
          "width_px":{"type":"integer","minimum":1},
          "height_px":{"type":"integer","minimum":1},
          "encoding":{"type":"string","minLength":1,"maxLength":32},
          "data_sha256":{"type":"string","pattern":"^[0-9a-f]{64}$"}
        }
      })",
      512};

  std::string encode_json() const {
    unsigned char digest[SHA256_DIGEST_LENGTH];
    SHA256(reinterpret_cast<const unsigned char*>(frame.data.data()), frame.data.size(), digest);
    constexpr char hex[] = "0123456789abcdef";
    std::string encoded;
    for (auto byte : digest) {
      encoded += hex[byte >> 4];
      encoded += hex[byte & 15];
    }
    return "{\"sample\":" + frame.sample + ",\"width_px\":" + std::to_string(frame.width) +
           ",\"height_px\":" + std::to_string(frame.height) +
           ",\"encoding\":" + isos::eos::detail::quote(frame.encoding) +
           ",\"data_sha256\":" + isos::eos::detail::quote(encoded) + "}";
  }
};

class PoolWitness : public isos::eos::SoftwareNode {
 public:
  PoolWitness(std::string_view, isos::eos::Host host) : SoftwareNode(host) {}

  static isos::eos::Declaration declaration() {
    return {"software",
            "pkg-island-mujoco-sim",
            "witness",
            "Witness a delivered image",
            {frame_.declaration()},
            {witness_.declaration()}};
  }

  std::int32_t input(std::string_view envelope) {
    auto frame = frame_.decode(envelope);
    if (!frame) return -1;
    return host_.emit(witness_, Witness{std::move(*frame)});
  }

 private:
  static constexpr isos::eos::Input<Frame> frame_{"frame", "Admitted pool image",
                                                  isos::eos::DataClass::Image};
  static constexpr isos::eos::Output<Witness> witness_{"witness", "Image identity and digest"};
};

ISOS_EOS_NATIVE_NODE(PoolWitness)
