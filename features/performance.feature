@kit
Feature: JSON at least as fast as OpenResty
  As a module developer moving code from OpenResty to neoc
  I want simd_json to decode and encode at least as fast as the cjson OpenResty ships
  So that the move costs me no speed

  Scenario Outline: <operation> is no slower than OpenResty's cjson
    When the neoc module kit benches <operation> against OpenResty's cjson
    Then simd_json takes at most 1.0 times cjson's time

    Examples:
      | operation    |
      | decode_queue |
      | encode_queue |
      | decode_page  |
      | encode_page  |
