Feature: Decode JSON into my data
  As a module developer
  I want a library I can pass JSON text to
  So that I get plain Luau values I can work with straight away

  Scenario: An object becomes a table keyed by name
    When I decode {"name":"ada","age":36}
    Then I get the value { name = "ada", age = 36 }

  Scenario: An array becomes a sequence
    When I decode ["build","release"]
    Then I get the value { "build", "release" }

  Scenario: A null member is still there, as simd_json.null
    When I decode {"port":null}
    Then I get the value { port = simd_json.null }

  Scenario: Escapes and non-ASCII text come back as Luau strings
    When I decode "Zoë\n✓"
    Then I get the value "Zoë\n✓"

  Scenario Outline: Text that is not JSON is reported, not raised
    When I decode <text>
    Then I get nil and a message

    Examples:
      | text                        |
      | {bad}                       |
      | {"a":1} trailing            |
      | [[[[ nested past 128 levels |

  Scenario: Passing something other than text is a programming error
    When I pass the number 42 to decode
    Then the call raises "string expected"
