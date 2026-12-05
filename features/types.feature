Feature: Types for my editor
  As a module developer
  I want declarations for everything simd_json exports
  So that luau-lsp checks my calls and completes the API as it really is

  Scenario: Every export is declared, and nothing else is
    Given the declarations in types/simd_json.d.luau
    When I list what require("simd_json") exports
    Then every export is declared, a function as a function
    And every declaration is exported
