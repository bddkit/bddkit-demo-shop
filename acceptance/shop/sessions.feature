Feature: Sessions and the profile

  The requests of a logged-in customer are signed with the key that the login agreed on.

  Scenario: Onboarding, from registration to the profile
    Given a registered customer
    When the customer confirms the address with the code from the letter
    Then the address is confirmed
    When the customer logs in
    Then the customer sees the profile

  Scenario: A request without a signature
    When someone asks for the profile without a signature
    Then the request is refused as unauthorized

  Scenario: A signature with another key
    Given a registered customer
    When the customer confirms the address with the code from the letter
    And the customer logs in
    And someone asks for the profile with another key
    Then the request is refused as unauthorized

  Scenario: A request after logout
    Given a registered customer
    When the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer logs out
    And the customer asks for the profile
    Then the request is refused as unauthorized
