Feature: An order that ends without a payment

  An order ends by the customer's choice or at its deadline, and its stock comes back.

  Background:
    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in

    # A variant of each scenario's own, so that nobody else changes its stock.

    And set variable "sku" to "IT-<<unique()>>"
    And I have "product_variants" with "sku: <<sku>>, product: zephyr-handbook, attributes: {}, stock: 5"
    And the customer puts 2 of "<<sku>>" into the cart
    And the customer orders the cart
    And the order is placed

  Scenario: An order past its deadline expires
    The stock comes back, and the payment link takes no card.

    Given I should have "product_variants" with "sku: <<sku>>, stock: 3"
    When I update "orders" with "expires_at: 2000-01-01T00:00:00Z" where "id: <<order_id>>"
    Then the order becomes "expired"
    And I should have "product_variants" with "sku: <<sku>>, stock: 5"
    When the customer pays with the card "4242424242424242"
    Then the payment takes no card
    When the customer cancels the order
    Then the order is refused because it is not open
    And I delete "product_variants" where "sku: <<sku>>"

  Scenario: A valid webhook does not reopen a cancelled order
    The signature is right, but the order has ended.

    When the customer cancels the order
    Then the order is cancelled
    And I should have "product_variants" with "sku: <<sku>>, stock: 5"
    Given a payment event "payment.paid" of 10000 cents
    And the event is signed with the webhook secret
    When the shop receives the event
    Then the webhook is accepted
    And I should have "orders" with "id: <<order_id>>, status: cancelled, paid_at: <<null>>"
    And I should have "product_variants" with "sku: <<sku>>, stock: 5"
    And I delete "product_variants" where "sku: <<sku>>"

  Scenario: An order whose payment is already closed can be cancelled
    The provider accepts closing a payment twice.

    When I read vault secret "secret/shop/payment" field "api_secret" into "api_secret"
    And the shop cancels the payment
    And the customer cancels the order
    Then the order is cancelled
    And I should have "product_variants" with "sku: <<sku>>, stock: 5"
    And I delete "product_variants" where "sku: <<sku>>"
