Feature: Edit a JSON document without corrupting it
  As a module developer
  I want a document I decode and encode again to come back the same
  So that I can read a file or a response, change it, and write it back

  Scenario: A document survives decoding and encoding
    When the JSON {"name":"ada","tags":["a","b"],"port":null,"ratio":0.5} is decoded and encoded again
    Then I get JSON equivalent to {"name":"ada","tags":["a","b"],"port":null,"ratio":0.5}

  Scenario: An empty array stays an array, and an empty object an object
    When the JSON {"ports":[],"labels":{}} is decoded and encoded again
    Then I get JSON equivalent to {"ports":[],"labels":{}}

  Scenario: Data survives encoding and decoding
    When the value { name = "ada", tags = { "a", "b" }, nested = { depth = 2 } } is encoded and decoded again
    Then I get the value { name = "ada", tags = { "a", "b" }, nested = { depth = 2 } }
