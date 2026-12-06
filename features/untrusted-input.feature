Feature: Refuse hostile input safely
  As a module developer handling input I do not control
  I want documents and data that would exhaust the stack refused with a message
  So that a hostile request cannot take my service down

  Scenario: A document nested past 127 levels is refused
    When I decode a document nested 200 levels deep
    Then I get nil and a message

  Scenario: Data nested past 127 levels is refused
    When I encode data nested 200 levels deep
    Then I get nil and a message mentioning "nests"

  Scenario: A table that contains itself is refused
    When I encode a table that contains itself
    Then I get nil and a message mentioning "nests"
