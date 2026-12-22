Feature: Registration and email confirmation

  A customer registers, receives a code by email and confirms the address.

  Scenario: Registration and confirmation
    Given a registered customer
    When the customer confirms the address with the code from the letter
    Then the address is confirmed

  Scenario: A taken address
    Given a registered customer
    When someone registers with the same address
    Then the address is reported as taken

  Scenario: A wrong code
    Given a registered customer
    When the customer enters a wrong code
    Then the code is refused as wrong
    When the customer confirms the address with the code from the letter
    Then the address is confirmed

  Scenario: No attempts left
    Given a registered customer
    When the customer uses up every attempt
    And the customer confirms the address with the code from the letter
    Then the code is refused because no attempts are left
    When the customer asks for a new code
    And the customer confirms the address with the code from the letter
    Then the address is confirmed

  Scenario: A new code retires the old one
    Given a registered customer
    And the customer reads the code from the letter
    When the customer asks for a new code
    And the customer enters the code
    Then the code is refused as wrong
    When the customer confirms the address with the code from the letter
    Then the address is confirmed
