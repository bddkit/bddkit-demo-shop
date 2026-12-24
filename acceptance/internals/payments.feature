Feature: The payment provider

  The provider behaves like a real one: it answers later, declines some cards and asks its callers for a secret.

  Background:
    Given the payment provider is up

  Scenario: A good card is paid after a moment
    The card is taken first and the result follows.

    Given a new payment of 1000 cents
    When the customer pays with the card "4242424242424242"
    Then the card is taken for processing
    And the payment becomes "paid"

  Scenario: A declined card, then a good one
    A decline leaves the payment open for another card.

    Given a new payment of 1000 cents
    When the customer pays with the card "4000000000000002"
    Then the card is taken for processing
    And the payment becomes "open"
    When the customer pays with the card "4242424242424242"
    Then the card is taken for processing
    And the payment becomes "paid"

  Scenario: A cancelled payment takes no card
    What the shop has closed cannot be paid.

    Given a new payment of 1000 cents
    When the shop cancels the payment
    And the customer pays with the card "4242424242424242"
    Then the payment takes no card

  Scenario: A wrong API secret is refused
    Only the holder of the API secret reads payments.

    Given a new payment of 1000 cents
    When someone asks for the payment with a wrong API secret
    Then the request is refused as unauthorized
