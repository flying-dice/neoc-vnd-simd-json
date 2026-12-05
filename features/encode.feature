Feature: Encode my data as JSON
  As a module developer
  I want a library I can pass my Luau data to
  So that I can encode it as JSON for an API, a file or a log

  Scenario: A table with names becomes an object
    When I encode { name = "ada", admin = true }
    Then I get JSON equivalent to {"name":"ada","admin":true}

  Scenario: A table with keys 1 to n becomes an array
    When I encode { "build", "release", 3 }
    Then I get the JSON ["build","release",3]

  Scenario: Nested data keeps its shape
    When I encode { user = { login = "ada", tags = { "a", "b" } } }
    Then I get JSON equivalent to {"user":{"login":"ada","tags":["a","b"]}}

  Scenario: An empty table is an empty object
    When I encode {}
    Then I get the JSON {}

  Scenario: Number keys in an object are written as text
    When I encode { [1] = "a", [2] = "b", note = "c" }
    Then I get JSON equivalent to {"1":"a","2":"b","note":"c"}

  Scenario: simd_json.null writes null
    When I encode { port = simd_json.null }
    Then I get the JSON {"port":null}

  Scenario Outline: Plain values are written as JSON values
    When I encode <value>
    Then I get the JSON <json>

    Examples:
      | value | json  |
      | 42    | 42    |
      | 1.5   | 1.5   |
      | true  | true  |
      | "ada" | "ada" |

  Scenario: Quotes and line breaks in text are escaped
    When I encode 'say "hi"\n'
    Then I get the JSON "say \"hi\"\n"

  Scenario Outline: Data JSON cannot hold is reported, not raised
    When I encode <value>
    Then I get nil and a message mentioning "<reason>"

    Examples:
      | value                        | reason       |
      | { f = function() end }       | function     |
      | 0 / 0                        | NaN          |
      | { [1] = "a", [3] = "c" }     | sparse array |
      | a table that contains itself | nests        |
