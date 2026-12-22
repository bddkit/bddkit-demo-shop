Feature: Registration and email confirmation

  A customer registers, receives a code by email and confirms the address.

  Scenario: Registration and confirmation
    The happy path: the code from the letter proves that the address belongs to the customer.

    # Registration

    Given a registered customer

    # Confirmation
    # The code is read from the letter in Mailpit.

    When the customer confirms the address with the code from the letter
    Then the address is confirmed

  Scenario: A taken address
    One address, one account.

    # The first registration

    Given a registered customer

    # The second registration with the same address

    When someone registers with the same address
    Then the address is reported as taken

  Scenario: A wrong code
    One mistake does not spoil the code from the letter.

    # Registration

    Given a registered customer

    # A wrong code is refused

    When the customer enters a wrong code
    Then the code is refused as wrong

    # The right code still works

    When the customer confirms the address with the code from the letter
    Then the address is confirmed

  Scenario: No attempts left
    Five wrong codes block the code, so it cannot be guessed. A new code opens the way again.

    # Registration

    Given a registered customer

    # Every attempt is used up
    # Even the right code is refused after that.

    When the customer uses up every attempt
    And the customer confirms the address with the code from the letter
    Then the code is refused because no attempts are left

    # A new code

    When the customer asks for a new code
    And the customer confirms the address with the code from the letter
    Then the address is confirmed

  Scenario: A new code retires the old one
    Only the latest code is valid.

    # Registration
    # The first code is read and kept.

    Given a registered customer
    And the customer reads the code from the letter

    # The old code after a resend

    When the customer asks for a new code
    And the customer enters the code
    Then the code is refused as wrong

    # The new code

    When the customer confirms the address with the code from the letter
    Then the address is confirmed
