Feature: Know why something cannot be converted
  As a module developer
  I want to be told why text or data cannot be converted, without my script crashing,
  and a mistake in how I call the library to fail loudly
  So that I can handle bad input and fix bad code

  Scenario Outline: Text that is not JSON is reported
    When I decode <text>
    Then I get nil and a message

    Examples:
      | text             |
      | {bad}            |
      | {"a":1} trailing |
      | empty text       |

  Scenario: Text that is not UTF-8 is reported
    When I decode text that is not UTF-8
    Then I get nil and a message

  Scenario Outline: Data JSON cannot hold is reported
    When I encode <value>
    Then I get nil and a message mentioning "<reason>"

    Examples:
      | value                            | reason       |
      | { f = function() end }           | function     |
      | 0 / 0                            | NaN          |
      | math.huge                        | infinity     |
      | { [1] = "a", [3] = "c" }         | sparse array |
      | { [true] = "yes" }               | key          |
      | coroutine.create(function() end) | thread       |
      | a string that is not UTF-8       | UTF-8        |

  Scenario: Passing something other than text to decode is a programming error
    When I pass the number 42 to decode
    Then the call raises "string expected"

  Scenario: Calling encode with nothing is a programming error
    When I call encode with nothing
    Then the call raises "value expected"
