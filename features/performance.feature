@kit
Feature: JSON as fast as OpenResty
  As a module developer moving code from OpenResty to neoc
  I want simd_json to decode and encode about as fast as the cjson OpenResty ships, never more than 50% slower,
  and to hear about it when it is more than 10% slower
  So that the move costs me no real speed

  Scenario Outline: <operation> is within 50% of OpenResty's cjson
    When the neoc module kit benches <operation> against OpenResty's cjson
    Then simd_json takes at most 1.5 times cjson's time

    Examples:
      | operation    |
      | decode_queue |
      | encode_queue |
      | decode_page  |
      | encode_page  |
