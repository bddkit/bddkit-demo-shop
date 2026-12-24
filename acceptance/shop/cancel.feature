Feature: Cancelling an order

  A customer may cancel an order that is not paid. Its payment link stops working.

  Background:
    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer puts 1 of "BK-035" into the cart
    And the customer orders the cart
    And the order is placed

  Scenario: A customer cancels an order
    Cancelling again changes nothing, and the cart does not come back.

    When the customer cancels the order
    Then the order is cancelled
    When the customer cancels the order
    Then the order is cancelled
    And the order becomes "cancelled"
    When the customer opens the cart
    Then the cart is empty

  Scenario: A paid order cannot be cancelled
    There are no refunds.

    When the customer pays with the card "4242424242424242"
    Then the card is taken for processing
    And the order becomes "paid"
    When the customer cancels the order
    Then the order is refused because it is not open

  Scenario: The payment link of a cancelled order takes no card
    No money is taken for an order that has ended.

    When the customer cancels the order
    Then the order is cancelled
    When the customer pays with the card "4242424242424242"
    Then the payment takes no card
