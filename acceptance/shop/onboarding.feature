Feature: Onboarding

  A new customer becomes known to the shop. The same file runs through the API and, in the storefront suite, by clicks.

  Scenario: Onboarding, from registration to the profile
    The whole way of a new customer in one scenario.

    # Registration and confirmation

    Given a registered customer
    When the customer confirms the address with the code from the letter
    Then the address is confirmed

    # Login and profile
    # The profile request is signed with the session key.

    When the customer logs in
    Then the customer sees the profile
