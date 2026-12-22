Feature: Login

  A confirmed customer logs in with SRP: the password never leaves the client, and the shop proves itself too.

  Scenario: Login
    The customer proves knowledge of the password without sending it.

    # A confirmed customer

    Given a registered customer
    When the customer confirms the address with the code from the letter
    Then the address is confirmed

    # Login

    And the customer logs in

  Scenario: A wrong password
    Knowing the address is not enough.

    # A confirmed customer

    Given a registered customer
    When the customer confirms the address with the code from the letter

    # Login with a wrong password

    And the customer logs in with a wrong password
    Then the login is refused as invalid

  Scenario: An address that is not confirmed
    The right password does not replace the confirmation of the address.

    # Registration without confirmation

    Given a registered customer

    # Login

    When the customer sends a login proof
    Then the login is refused because the address is not confirmed

  Scenario: A login proof works once
    A proof that was intercepted cannot be replayed.

    # A confirmed customer

    Given a registered customer
    When the customer confirms the address with the code from the letter

    # Login

    And the customer logs in

    # The same proof again

    And the customer sends the same login proof again
    Then the login is refused as invalid
