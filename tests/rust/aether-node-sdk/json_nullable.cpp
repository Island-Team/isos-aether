#include "isos_node_v1.hpp"

#include <cassert>

namespace {

using isos::eos::JsonNullable;
using isos::eos::JsonNumber;
using isos::eos::detail::append_field;
using isos::eos::detail::encode_json;
using isos::eos::detail::JsonReader;

struct Record {
  std::optional<JsonNullable<std::string>> field;

  bool decode_record(JsonReader& reader) {
    return reader.object([&](const std::string& key) {
      return key == "field" && !field && reader.read(field);
    });
  }

  std::string encode_json() const {
    std::string result = "{";
    if (field) append_field(result, "field", *field);
    return result + '}';
  }
};

}  // namespace

int main() {
  for (const std::string_view json : {"{}", R"({"field":null})", R"({"field":"text"})"}) {
    JsonNullable<Record> record;
    JsonReader reader(json);
    assert(reader.read(record) && reader.finished());
    assert(record.value);
    assert(record.value->field.has_value() == (json != "{}"));
    if (record.value->field) {
      assert(record.value->field->value.has_value() == (json != R"({"field":null})"));
    }
    assert(encode_json(record) == json);
  }

  JsonNullable<std::vector<JsonNullable<JsonNumber>>> numbers;
  JsonReader good("[null,2,3.0]");
  assert(good.read<true>(numbers) && good.finished());
  assert(encode_json(numbers) == "[null,2,3.0]");

  JsonReader null(" null ");
  assert(null.read<true>(numbers) && null.finished());
  assert(!numbers.value);
  assert(encode_json(numbers) == "null");

  JsonReader fraction("[null,1.5]");
  assert(!fraction.read<true>(numbers));
  JsonReader number("[null,1.5]");
  assert(number.read(numbers) && number.finished());
  assert(encode_json(numbers) == "[null,1.5]");
}
