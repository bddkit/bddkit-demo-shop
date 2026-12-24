Feature: What the shop stores about an order

  Checks of the database and Vault behind an order.

  Background:
    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in

  Scenario: The address is encrypted under the customer id
    A leaked database shows no address, and the ciphertext is bound to its customer.

    Given the customer puts 1 of "BK-035" into the cart
    When the customer orders the cart
    Then the order is placed
    When I extract "address_enc" from "orders" with "id: <<order_id>>" as "stored_address"
    Then variable "stored_address" should match "^vault:v\d+:"

    # Only the owner's id opens the ciphertext

    Given I use "shop" vault
    When I decrypt "<<stored_address>>" with vault transit key "shop-pii" into "address" with context "<<customer_id>>"
    Then variable "address" should contain "12 Brivibas iela"
    And vault transit key "shop-pii" should not decrypt "<<stored_address>>" with context "<<uuid()>>"

  Scenario: The stock goes down by the ordered quantity
    The order keeps a copy of what was bought, apart from the catalog.

    # A variant of this scenario's own, so that nobody else changes its stock.

    Given set variable "sku" to "IT-<<unique()>>"
    And I have "product_variants" with "sku: <<sku>>, product: zephyr-handbook, attributes: {}, stock: 5"
    And the customer puts 2 of "<<sku>>" into the cart
    When the customer orders the cart
    Then the order is placed
    And I should have "product_variants" with "sku: <<sku>>, stock: 3"
    And I should have "orders" with "id: <<order_id>>, customer_id: <<customer_id>>, status: awaiting_payment"
    And I should have "order_items" with "order_id: <<order_id>>, sku: <<sku>>, price_cents: 5000, quantity: 2"

    # The variant goes, and the order keeps its item.

    When I delete "product_variants" where "sku: <<sku>>"
    Then I should have "order_items" with "order_id: <<order_id>>, sku: <<sku>>"

  Scenario: The last item is sold once
    The second customer to order it is refused.

    Given set variable "sku" to "IT-<<unique()>>"
    And I have "product_variants" with "sku: <<sku>>, product: zephyr-handbook, attributes: {}, stock: 1"
    And the customer puts 1 of "<<sku>>" into the cart
    When the customer orders the cart
    Then the order is placed

    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer puts 1 of "<<sku>>" into the cart
    When the customer orders the cart
    Then the order is refused because "<<sku>>" is sold out
    And I should have "product_variants" with "sku: <<sku>>, stock: 0"
    And I should not have "orders" with "customer_id: <<customer_id>>"
    And I delete "product_variants" where "sku: <<sku>>"
