@serial(maintenance)
Feature: A payment webhook that is lost

  A webhook the shop ignores changes nothing in its database, so the scenario reads the log of the payment provider to know when it was delivered. That needs `docker compose`, so the scenario is part of the maintenance suite.

  Scenario: A paid order whose webhook is lost
    The shop believes the order cancelled when the webhook of the payment arrives, so it takes the event and changes nothing, and the provider sends it no more. To the shop put back into waiting, the webhook never came.

    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer puts 1 of "BK-035" into the cart
    When the customer orders the cart
    Then the order is placed

    # The webhook arrives while the order is cancelled

    Given I start the "provider log" process running "exec docker compose logs -f --no-color payment-provider"
    When I update "orders" with "status: cancelled" where "id: <<order_id>>"
    And the customer pays with the card "4242424242424242"
    Then the card is taken for processing
    And I expect the next assertion to pass within 30 seconds
    And the "provider log" process output contains "delivery <<payment_id>> payment.paid: 200"

    # The order waits again, past its deadline

    When I update "orders" with "status: awaiting_payment, expires_at: 2000-01-01T00:00:00Z" where "id: <<order_id>>"
    Then the order becomes "paid"
    And I should have "orders" with "id: <<order_id>>, paid_at!: <<null>>"
    And the letter of the paid order lists 1 of "BK-035", "54.90" EUR in all
    And the customer has exactly one letter about the payment
