Feature: Decode JSON into my data
  As a module developer
  I want to pass JSON text to a library and get plain Luau values back
  So that I can use an API response or a config file straight away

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

  Scenario Outline: Numbers come back as Luau numbers
    When I decode <json>
    Then I get the value <value>

    Examples:
      | json   | value |
      | 36     | 36    |
      | -7     | -7    |
      | 2.5    | 2.5   |
      | 1e3    | 1000  |

  Scenario: A whole number past 2^53 comes back as the nearest Luau number
    When I decode 9007199254740993
    Then I get the value 9007199254740992

  Scenario Outline: A document can be a single plain value
    When I decode <json>
    Then I get the value <value>

    Examples:
      | json  | value          |
      | true  | true           |
      | "ada" | "ada"          |
      | null  | simd_json.null |

  Scenario: When a name repeats, the last value wins
    When I decode {"port":80,"port":8080}
    Then I get the value { port = 8080 }
