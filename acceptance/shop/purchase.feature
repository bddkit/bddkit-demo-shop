Feature: Purchase

  A guest fills a cart, logs in, orders, pays at the payment provider and receives a letter.

  Scenario: From a guest's cart to a paid order with its letter
    The provider tells the shop about the payment a moment after the card is taken.

    When a guest puts 1 of "BK-035" into a new cart
    And a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer takes over the guest's cart
    Then the cart takes over the items
    When the customer orders the cart
    Then the order is placed
    When the customer pays with the card "4242424242424242"
    Then the card is taken for processing
    And the order becomes "paid"
    And the letter of the paid order lists 1 of "BK-035", "54.90" EUR in all

  Scenario: A declined card, then a good one
    A decline leaves the order open for another card.

    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer puts 1 of "BK-035" into the cart
    When the customer orders the cart
    Then the order is placed
    When the customer pays with the card "4000000000000002"
    Then the card is taken for processing
    And the shop learns of the decline
    And the order becomes "awaiting_payment"
    When the customer pays with the card "4242424242424242"
    Then the card is taken for processing
    And the order becomes "paid"
    And the letter of the paid order lists 1 of "BK-035", "54.90" EUR in all
