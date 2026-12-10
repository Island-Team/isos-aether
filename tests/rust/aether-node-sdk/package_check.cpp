#include <cassert>
#include <sstream>
#include <string>
#include <string_view>

#include "isos_package_check.hpp"

namespace {

using namespace isos::package_check;

constexpr std::string_view draft =
    R"({"protocol":"isos.package-check@v1","package":{"id":"vendor/camera","version":"1.2.3"},"scope":"draft","services":[],"config":{"width":1000,"test/data":{"~key":[null,1]}}})";
constexpr std::string_view selected =
    R"({"protocol":"isos.package-check@v2","package":{"id":"vendor/camera","version":"1.2.3","uuid":"737f2205-e5d0-4273-a818-69a30a7d5613"},"scope":"selection","services":["left"],"config":{"width":1280},"inputs":{"calibration":{"path":"/inputs/calibration","sha256":"abababababababababababababababababababababababababababababababab"}}})";

void accepts_v1_and_v2() {
  std::istringstream v1{std::string(draft)};
  std::ostringstream rejected;
  assert(serve(v1, rejected, [](const Request& request) {
           assert(request.protocol == "isos.package-check@v1");
           assert(request.package.id == "vendor/camera" && !request.package.uuid);
           assert(request.scope == Scope::Draft && request.services.empty() && !request.inputs);
           assert(request.at("/test~1data/~0key/0") == "null");
           assert(request.at("/test~1data/~0key/1") == "1");
           assert(!request.at("/test~1data/~0key/01"));
           assert(!request.at("/test~1data/~0key/2"));
           assert(request.at("") == request.config);
           return Reply{Status::Error, "Unsupported \"width\"", "/width"};
         }) == 0);
  assert(rejected.str() ==
         R"({"status":"error","message":"Unsupported \"width\"","path":"/width"})");

  std::istringstream v2{std::string(selected)};
  std::ostringstream passed;
  assert(serve(v2, passed, [](const Request& request) {
           assert(request.scope == Scope::Selection &&
                  request.services == std::vector<std::string>{"left"});
           assert(request.package.uuid == "737f2205-e5d0-4273-a818-69a30a7d5613");
           assert(request.inputs &&
                  request.inputs->at("calibration").path == "/inputs/calibration");
           assert(request.at("/width") == "1280");
           return Reply{Status::Ok, "已验证"};
         }) == 0);
  assert(passed.str() == R"({"status":"ok","message":"已验证"})");
}

void invalid_requests_do_not_call_checker() {
  const std::string legacy(draft);
  std::string wrong_path(selected);
  wrong_path.replace(wrong_path.find("/inputs/calibration"), 19, "/inputs/another");
  std::string unknown_scope(legacy);
  unknown_scope.replace(unknown_scope.find(R"("scope":"draft")"), 15, R"("scope":"unknown")");
  const std::vector<std::string> invalid = {
      "",
      legacy + "{}",
      legacy.substr(0, legacy.size() - 1) + R"(,"inputs":null})",
      legacy.substr(0, legacy.size() - 1) + R"(,"config":{}})",
      std::string(selected.substr(0, selected.find(R"(,"inputs")"))) + "}",
      wrong_path,
      unknown_scope,
      std::string(1'048'577, ' '),
  };
  for (const auto& bytes : invalid) {
    std::istringstream input(bytes);
    std::ostringstream output;
    bool called = false;
    assert(serve(input, output, [&](const Request&) {
             called = true;
             return Reply{Status::Ok, "Unexpected"};
           }) != 0);
    assert(!called && output.str().empty());
  }
}

void invalid_replies_never_write_json() {
  const std::vector<Reply> invalid = {
      Reply{Status::Error, ""},
      Reply{Status::Error, "\xc2\xa0\xe3\x80\x80"},
      Reply{Status::Error, "bad\nmessage"},
      Reply{Status::Error, "bad\xc2\x85"},
      Reply{Status::Error, "\xff"},
      Reply{Status::Error, std::string(2049, 'x')},
      Reply{Status::Error, "Missing", "/bad"},
      Reply{Status::Error, "Not a pointer", ""},
  };
  for (const Reply& reply : invalid) {
    std::istringstream input{std::string(draft)};
    std::ostringstream output;
    assert(serve(input, output, [&](const Request&) { return reply; }) != 0);
    assert(output.str().empty());
  }
}

}  // namespace

int main() {
  accepts_v1_and_v2();
  invalid_requests_do_not_call_checker();
  invalid_replies_never_write_json();
}
