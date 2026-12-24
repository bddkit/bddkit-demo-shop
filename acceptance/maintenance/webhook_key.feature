@serial(maintenance)
Feature: A changed webhook key

  The webhook secret is changed in Vault while the shop runs. The shop keeps a secret for a few seconds only.

  Scenario: The new key is taken over and the old one is refused
    No restart, and purchases go on.

    # An order to send events about

    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer puts 1 of "BK-035" into the cart
    When the customer orders the cart
    Then the order is placed

    # The change

    When I read vault secret "secret/shop/payment" field "webhook_secret" into "old_secret"
    And set variable "new_secret" to "webhook-<<unique()>>"
    And I patch vault secret "secret/shop/payment" with:
      | field          | value          |
      | webhook_secret | <<new_secret>> |

    # The new key
    # A decline leaves the order open, so it is safe to repeat.

    Given a payment event "payment.declined" of 5490 cents
    And set variable "signing_secret" to "<<new_secret>>"
    And set variable "signed_at" to "<<live_now(unix)>>"
    And the signature is computed
    When the shop receives the event
    And I expect the next assertion to pass within 15 seconds
    Then the response code is 200

    # The old key

    Given set variable "signing_secret" to "<<old_secret>>"
    And the signature is computed
    When the shop receives the event
    Then the webhook is refused as badly signed

    # A new purchase, paid at the provider

    Given the customer puts 1 of "BK-035" into the cart
    When the customer orders the cart
    Then the order is placed
    When the customer pays with the card "4242424242424242"
    Then the card is taken for processing
    And the order becomes "paid"
    And the letter of the paid order lists 1 of "BK-035", "54.90" EUR in all
