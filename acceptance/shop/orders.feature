Feature: Orders

  A customer turns the cart into an order that waits for payment.

  Background:
    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in

  Scenario: A customer places an order and the cart is empty
    The order copies the items and their prices, and the cart starts again.

    Given the customer puts 1 of "BK-035" into the cart
    When the customer orders the cart
    Then the order is placed
    And the order holds 1 of "BK-035"
    And the order costs 5000 cents, delivery 490 cents, 5490 cents in all with 953 cents VAT
    When the customer opens the cart
    Then the cart is empty
    When the customer opens the order
    Then the order is shown with its address
    When the customer lists the orders
    Then the list shows the order first, without an address

  Scenario: An empty cart
    There is nothing to order.

    When the customer orders the cart
    Then the order is refused because the cart is empty

  Scenario: A sold-out product
    Nothing that is not in stock is ordered, and the cart keeps it.

    Given the customer puts 1 of "EL-003" into the cart
    When the customer orders the cart
    Then the order is refused because "EL-003" is sold out
    When the customer opens the cart
    Then the cart holds 1 of "EL-003"

  Scenario: An order of another customer
    One customer learns nothing about the order of another.

    Given the customer puts 1 of "BK-035" into the cart
    And the customer orders the cart
    And the order is placed
    And a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    When the customer opens the order
    Then there is no such order

  Scenario: A guest cannot order
    An order needs an account.

    When a guest orders the cart
    Then the request is refused as unauthorized
