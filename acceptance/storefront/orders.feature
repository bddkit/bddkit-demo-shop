Feature: The customer's orders
  The list of orders and the page of one order.

  Background:
    Given the shop is up

  Scenario Outline: An order is listed and cancelled, <browser>
    Given I use "<browser>" browser
    And a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer sees the profile
    When I follow "Your orders"
    Then the page says "You have no orders yet"
    And the page fits the window
    And the page has no accessibility violations
    When the customer puts 1 of "BK-035" into the cart
    And the customer orders the cart
    Then the order is placed
    When I am on "/orders/<<order_id>>"
    Then the page says "Awaiting payment"
    And the page says "minutes left to pay"
    And the page says "Zephyr Handbook"
    And the page says "54.90 EUR"
    And the page says "12 Brivibas iela"
    And the page says "Latvia"
    And the page fits the window
    And the page has no accessibility violations
    When I press "Cancel order"
    # One press asks, and the order is as it was until the answer.
    Then the page says "The items do not go back to your cart"
    And the page fits the window
    And the page has no accessibility violations
    And I should have "orders" with "id: <<order_id>>, status: awaiting_payment"
    When I press "Yes, cancel the order"
    # The order's page names the list too, so the list is waited for by its rows.
    Then I expect the next assertion to pass within "10" seconds
    And the "main .orders" element should contain "Cancelled"
    And I should be on "/orders"
    And the page says "Your order was cancelled"
    And the page says "<<order_id>>"
    And the page fits the window
    And the page has no accessibility violations
    When I follow "<<order_id>>"
    Then the page says "12 Brivibas iela"
    And the "main .status" element should contain "Cancelled"
    And the "main" element should not contain "Cancel order"
    And the page fits the window
    And the page has no accessibility violations
    And the browser console should have no errors

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |

  Scenario Outline: An order past its deadline shows as expired without a reload, <browser>
    Given I use "<browser>" browser
    And a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer puts 1 of "BK-035" into the cart
    When the customer orders the cart
    Then the order is placed
    When I am on "/orders/<<order_id>>"
    Then the page says "Awaiting payment"
    # Lost by a load, so it shows that the page was never left.
    When I execute the script "window.stayed = 'yes'"
    And I update "orders" with "expires_at: 2000-01-01" where "id: <<order_id>>"
    Then the page says "Expired"
    And the "main" element should not contain "left to pay"
    And the "main" element should not contain "Cancel order"
    When I execute the script "return window.stayed"
    Then variable "script_result" should be equal to "yes"
    And the page fits the window
    And the page has no accessibility violations
    And the browser console should have no errors

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |

  Scenario Outline: A payment shows on the open order, in the database and in the letter, <browser>
    Given I use "<browser>" browser
    And a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer sees the profile
    And the customer number is noted
    And the customer puts 1 of "BK-035" into the cart
    When the customer orders the cart
    Then the order is placed
    When I am on "/orders/<<order_id>>"
    Then the page says "Awaiting payment"
    When I execute the script "window.stayed = 'yes'"
    # The card goes to the provider past the browser, so the page only hears of it from the shop.
    And I extract "payment_id" from "orders" with "id: <<order_id>>" as "payment_id"
    Given I use "payment" api
    And the request body is:
      """
      {"card": "4242424242424242"}
      """
    When I request "/pay/<<payment_id>>" using HTTP POST
    Then the response code is 202
    Given I use "shop" api
    Then the page says "Paid"
    And the page says "We write to the email address of your account when an order is paid"
    And the "main" element should not contain "Cancel order"
    When I execute the script "return window.stayed"
    Then variable "script_result" should be equal to "yes"
    And the page fits the window
    And the page has no accessibility violations
    And the browser console should have no errors
    And I should have "orders" with "id: <<order_id>>, customer_id: <<customer_id>>, status: paid"
    When I extract "address_enc" from "orders" with "id: <<order_id>>" as "stored_address"
    Then variable "stored_address" should match "^vault:v\d+:"
    When I decrypt "<<stored_address>>" with vault transit key "shop-pii" into "address" with context "<<customer_id>>"
    Then variable "address" should contain "12 Brivibas iela"
    And vault transit key "shop-pii" should not decrypt "<<stored_address>>" with context "<<uuid()>>"
    And the letter of the paid order lists 1 of "BK-035", "54.90" EUR in all

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |

  Scenario: An order is shown to its customer only
    Given I use "desktop-light" browser
    And a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer puts 1 of "BK-035" into the cart
    When the customer orders the cart
    Then the order is placed
    Given I use "phone-dark" browser
    When I am on "/orders/<<order_id>>"
    # A guest gets the login form at the same address.
    Then the page says "New here?"
    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    When I am on "/orders/<<order_id>>"
    Then the page says "Order not found"
    And the "main" element should not contain "Zephyr Handbook"
    And the page fits the window
    And the page has no accessibility violations
    When I follow "Go to your orders"
    Then the page says "You have no orders yet"

  Scenario Outline: The purchase at phone width, <browser>
    Given I use "<browser>" browser
    When a guest puts 1 of "BK-035" into a new cart
    And a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer takes over the guest's cart
    Then the cart takes over the items
    And the page fits the window
    When the customer orders the cart
    Then the order is placed
    When the customer pays with the card "4000000000000002"
    Then the card is taken for processing
    And the order becomes "awaiting_payment"
    And the page says "If your card was declined, nothing was charged"
    And the page fits the window
    And the page has no accessibility violations
    When the customer pays with another card "4242424242424242"
    Then the card is taken for processing
    And the order becomes "paid"
    And the page fits the window
    And the page has no accessibility violations
    When I look at the window
    Then variable "window" should be equal to "390 <theme>"

    Examples:
      | browser     | theme |
      | phone-light | light |
      | phone-dark  | dark  |
