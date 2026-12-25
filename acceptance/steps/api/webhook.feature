Feature: Webhook steps

  The scenario plays the payment provider: it signs an event as the provider does and sends it to the shop.

  Background:
    Every request of these steps goes to the shop.

    Given I use "shop" api

  @imports(order_id)
  @exports(webhook_body)
  Scenario: a payment event "{event:text}" of {amount:uint} cents
    Writes an event about the payment of the order. The spaces stay: the signature is over the bytes as sent.

    When I extract "payment_id" from "orders" with "id: <<order_id>>" as "payment_id"
    And set variable "event_id" to "evt-<<unique()>>"
    And I execute script to "webhook_body":
      """
      `{ "id": "${vars.event_id}", "type": "${vars.event}", "payment_id": "${vars.payment_id}", "reference": "${vars.order_id}", "amount_cents": ${vars.amount}, "currency": "EUR" }`
      """

  @imports(webhook_body,signing_secret,signed_at)
  @exports(signature)
  Scenario: the signature is computed
    The value of `Payment-Signature`: HMAC-SHA-256 over `<t>.<body>`.

    When I execute script to "signature":
      """
      let t = vars.signed_at;
      let mac = hex(hmac_sha256(vars.signing_secret, t + "." + vars.webhook_body));
      `t=${t},v1=${mac}`
      """

  @imports(webhook_body)
  @exports(signature)
  Scenario: the event is signed with the webhook secret
    Signs as the provider does, with the secret from Vault.

    Given I use "root" vault
    When I read vault secret "secret/shop/payment" field "webhook_secret" into "signing_secret"
    And set variable "signed_at" to "<<live_now(unix)>>"
    And the signature is computed

  @imports(webhook_body)
  @exports(signature)
  Scenario: the event is signed with a forged secret
    Signs as somebody who guesses the secret.

    Given set variable "signing_secret" to "forged-webhook-secret"
    And set variable "signed_at" to "<<live_now(unix)>>"
    And the signature is computed

  @imports(webhook_body)
  @exports(signature)
  Scenario: the event is signed with the webhook secret 6 minutes ago
    A right signature that is too old.

    Given I use "root" vault
    When I read vault secret "secret/shop/payment" field "webhook_secret" into "signing_secret"
    And set variable "signed_at" to "<<live_now(unix, -6m)>>"
    And the signature is computed

  @imports(webhook_body,signature)
  Scenario: the shop receives the event
    Sends the signed bytes to the webhook.

    Given the "Payment-Signature" request header is "<<signature>>"
    And the request body is:
      """
      <<webhook_body>>
      """
    When I request "/webhooks/payment" using HTTP POST

  Scenario: the webhook is accepted
    Checks that the shop took the event.

    Then the response code is 200

  Scenario: the webhook is refused as badly signed
    Checks the refusal of a signature that is wrong or too old.

    Then the response code is 401
    And the response body contains JSON:
      """
      {"error": {"code": "invalid_signature"}}
      """

  Scenario: the webhook is refused as not matching the order
    Checks the refusal of another payment, amount or currency.

    Then the response code is 422
    And the response body contains JSON:
      """
      {"error": {"code": "payment_mismatch"}}
      """

  @imports(order_id)
  Scenario: the order has not been paid
    Checks the database: nothing changed.

    Then I should have "orders" with "id: <<order_id>>, status: awaiting_payment, paid_at: <<null>>"

  @imports(order_id)
  Scenario: the decline is recorded and the order still waits
    Checks the database: the time of the decline is kept.

    Then I should have "orders" with "id: <<order_id>>, status: awaiting_payment, last_decline_at!: <<null>>"

  @imports(order_id)
  @exports(declined_at)
  Scenario: the time of the decline is noted
    Reads it from the database.

    When I extract "last_decline_at" from "orders" with "id: <<order_id>>" as "declined_at"

  @imports(order_id,declined_at)
  Scenario: the decline still has the noted time
    Checks the database: the time has not moved.

    Then I should have "orders" with "id: <<order_id>>, last_decline_at: <<declined_at>>"

  @imports(customer_email)
  Scenario: the customer has exactly one letter about the payment
    Waits for the letter, then gives a second one time to arrive.

    Given I use "mailpit" api
    And the query parameter "query" is "to:<<customer_email>> subject:paid"
    When I request "/api/v1/search" using HTTP GET
    And I expect the next assertion to pass within 10 seconds
    Then the JSON node "messages" should have at least 1 elements
    When I sleep 3 seconds
    And the query parameter "query" is "to:<<customer_email>> subject:paid"
    And I request "/api/v1/search" using HTTP GET
    Then the JSON node "messages" should have 1 elements
