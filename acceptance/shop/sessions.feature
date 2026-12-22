Feature: Sessions and the profile

  The requests of a logged-in customer are signed with the key that the login agreed on.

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

  Scenario: A request without a signature
    The profile is not public.

    When someone asks for the profile without a signature
    Then the request is refused as unauthorized

  Scenario: A signature with another key
    A session id without its key is useless.

    # A logged-in customer

    Given a registered customer
    When the customer confirms the address with the code from the letter
    And the customer logs in

    # A request signed with a foreign key

    And someone asks for the profile with another key
    Then the request is refused as unauthorized

  Scenario: A request after logout
    Logging out ends the session on the server.

    # A logged-in customer

    Given a registered customer
    When the customer confirms the address with the code from the letter
    And the customer logs in

    # Logout

    And the customer logs out

    # The old session no longer works

    And the customer asks for the profile
    Then the request is refused as unauthorized
