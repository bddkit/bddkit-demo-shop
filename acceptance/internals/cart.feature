Feature: What the shop stores about a cart

  Checks of the database behind the guest's cart.

  Scenario: No token in plain text
    A leaked database opens no guest's cart.

    # A variant of this scenario's own, so that its cart can be found.

    Given set variable "sku" to "IT-<<unique()>>"
    And I have "product_variants" with "sku: <<sku>>, product: zephyr-handbook, attributes: {}, stock: 1"
    When a guest puts 1 of "<<sku>>" into a new cart

    # What the database holds: a SHA-256, not the token.

    And I extract "cart_id" from "cart_items" with "sku: <<sku>>" as "cart_id"
    And I extract "token_hash" from "carts" with "id: <<cart_id>>" as "stored_token"
    Then variable "stored_token" should match "^[0-9a-f]{64}$"
    And variable "stored_token" should not contain "<<cart_secret>>"
    And I should not have "carts" with "token_hash: <<cart_secret>>"

    # The variant goes, and its item with it.
    And I delete "product_variants" where "sku: <<sku>>"
