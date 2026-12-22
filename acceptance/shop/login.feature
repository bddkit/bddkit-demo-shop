Feature: Login

  A confirmed customer logs in with SRP: the password never leaves the client, and the shop proves itself too.

  Scenario: Login
    Given a registered customer
    When the customer confirms the address with the code from the letter
    Then the address is confirmed
    And the customer logs in

  Scenario: A wrong password
    Given a registered customer
    When the customer confirms the address with the code from the letter
    And the customer logs in with a wrong password
    Then the login is refused as invalid

  Scenario: An address that is not confirmed
    Given a registered customer
    When the customer sends a login proof
    Then the login is refused because the address is not confirmed

  Scenario: A login proof works once
    Given a registered customer
    When the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer sends the same login proof again
    Then the login is refused as invalid
