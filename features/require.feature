Feature: Require simd_json in neoc
  As a module developer
  I want to require simd_json like any other module once it is installed and granted
  So that a script cannot load native code nobody allowed

  Scenario: An installed and granted module loads
    Given simd_json is installed on LUA_CPATH
    And the script is allowed simd_json
    When the script requires simd_json
    Then it gets the module

  Scenario: A module that is not granted is refused
    Given simd_json is installed on LUA_CPATH
    And the script is not allowed simd_json
    When the script requires simd_json
    Then neoc refuses with a permission error naming simd_json

  Scenario: A module that is not installed is not found
    Given simd_json is not on LUA_CPATH
    And the script is allowed simd_json
    When the script requires simd_json
    Then neoc reports the module is not found and lists the paths it tried
