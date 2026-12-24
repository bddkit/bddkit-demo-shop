Feature: The payment webhook

  Only the payment provider, who knows the webhook secret, makes an order paid.

  Background:
    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer puts 1 of "BK-035" into the cart
    And the customer orders the cart
    And the order is placed

  Scenario: A signed webhook is accepted
    The scenario knows the secret, so the shop believes it.

    Given a payment event "payment.paid" of 5490 cents
    And the event is signed with the webhook secret
    When the shop receives the event
    Then the webhook is accepted
    And I should have "orders" with "id: <<order_id>>, status: paid, paid_at!: <<null>>"
    And the letter of the paid order lists 1 of "BK-035", "54.90" EUR in all

  Scenario: A forged signature
    A secret that is not the provider's signs nothing.

    Given a payment event "payment.paid" of 5490 cents
    And the event is signed with a forged secret
    When the shop receives the event
    Then the webhook is refused as badly signed
    And the order has not been paid

  Scenario: A signature that is too old
    A webhook somebody has kept cannot be sent later.

    Given a payment event "payment.paid" of 5490 cents
    And the event is signed with the webhook secret 6 minutes ago
    When the shop receives the event
    Then the webhook is refused as badly signed
    And the order has not been paid

  Scenario: A wrong amount
    A payment of less than the order costs does not pay it.

    Given a payment event "payment.paid" of 5489 cents
    And the event is signed with the webhook secret
    When the shop receives the event
    Then the webhook is refused as not matching the order
    And the order has not been paid

  Scenario: The same event twice gives one letter
    The provider repeats an event until it is answered.

    Given a payment event "payment.paid" of 5490 cents
    And the event is signed with the webhook secret
    When the shop receives the event
    Then the webhook is accepted
    When the shop receives the event
    Then the webhook is accepted
    And the customer has exactly one letter about the payment

  Scenario: A declined card is recorded
    The order stays open for another card.

    Given a payment event "payment.declined" of 5490 cents
    And the event is signed with the webhook secret
    When the shop receives the event
    Then the webhook is accepted
    And the decline is recorded and the order still waits

  Scenario: A repeated decline changes nothing
    The provider repeats an event it got no answer to.

    Given a payment event "payment.declined" of 5490 cents
    And the event is signed with the webhook secret
    When the shop receives the event
    Then the webhook is accepted
    And the decline is recorded and the order still waits
    And the time of the decline is noted
    And the decline still has the noted time
    When the shop receives the event
    Then the webhook is accepted
    And the decline still has the noted time
