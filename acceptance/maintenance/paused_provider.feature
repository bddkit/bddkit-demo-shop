@serial(maintenance)
Feature: The shop while the payment provider does not answer

  A checkout needs the provider. While it is paused the shop refuses the order and keeps everything as it was. The guard process unpauses the provider when the scenario ends, passed or failed, or when `bddkit` itself is killed.

  Scenario: The order goes through after the outage
    Nothing is lost to an outage of the provider.

    # Safety net

    Given I start the "provider guard" process running "exec sh acceptance/maintenance/guard.sh payment-provider"
    And I expect the next assertion to pass within 10 seconds
    Then the "provider guard" process output contains "ready"

    # A cart with a variant of this scenario's own

    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And set variable "sku" to "IT-<<unique()>>"
    And I have "product_variants" with "sku: <<sku>>, product: zephyr-handbook, attributes: {}, stock: 5"
    And the customer puts 2 of "<<sku>>" into the cart

    # Checkout while the provider does not answer

    When I run the command "docker compose pause payment-provider"
    Then the command exit code is 0
    When the customer orders the cart
    And I run the command "docker compose unpause payment-provider"
    Then the command exit code is 0
    And the order is refused because the payment provider is unavailable
    And I should have "product_variants" with "sku: <<sku>>, stock: 5"
    And I should not have "orders" with "customer_id: <<customer_id>>"
    When the customer opens the cart
    Then the cart holds 2 of "<<sku>>"

    # After the outage

    When the customer orders the cart
    Then the order is placed
    And I should have "product_variants" with "sku: <<sku>>, stock: 3"
    And I delete "product_variants" where "sku: <<sku>>"
