#include <cassert>

#include "isos_node_v1.hpp"

namespace {

struct Sample {
  static constexpr isos::eos::Datatype datatype{"example.sample@v0.2", "0.2", "Test sample", "",
                                                128};
};

std::string expected(std::string_view port_type, std::string_view data_class) {
  return R"({"name":"sample","port_type":")" + std::string(port_type) +
         R"(","data_type":"example.sample@v0.2","description":"sample",)"
         R"("required":true,"cardinality":"one","transport":"in_process","data_class":")" +
         std::string(data_class) +
         R"(","delivery_mode":"event","contract":{"owner":"eos","id":"example.sample@v0.2","version":"0.2"}})";
}

}  // namespace

int main() {
  using isos::eos::DataClass;
  using isos::eos::Input;
  using isos::eos::Output;
  using isos::eos::PortDirection;

  const isos::eos::Port legacy{"sample", Sample::datatype, {}};
  assert(legacy.metadata(PortDirection::Input) == expected("sub", "event"));
  assert(legacy.metadata(PortDirection::Output) == expected("pub", "event"));
  try {
    Input<Sample>{"sample"}.declaration().metadata(PortDirection::Output);
    assert(false);
  } catch (const std::runtime_error&) {
    // A typed input cannot masquerade as a publication.
  }

  assert(Input<Sample>{"sample"}.declaration().metadata() == expected("sub", "event"));
  assert(Output<Sample>{"sample"}.declaration().metadata() == expected("pub", "event"));
  assert((Input<Sample>{"sample", {}, DataClass::Image}.declaration().metadata() ==
          expected("sub", "image")));
  assert((Output<Sample>{"sample", {}, DataClass::Image}.declaration().metadata() ==
          expected("pub", "image")));
  assert((Input<Sample>{"sample", {}, DataClass::Observation}.declaration().metadata() ==
          expected("sub", "observation")));
  assert((Output<Sample>{"sample", {}, DataClass::Observation}.declaration().metadata() ==
          expected("pub", "observation")));
}
