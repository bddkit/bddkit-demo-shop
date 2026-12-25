Feature: Payment steps

  Background:
    Every request of these steps goes to the payment provider.

    Given I use "payment" api

  Scenario: the payment provider is up
    Checks that the provider answers.

    When I request "/healthz" using HTTP GET
    Then the response code is 200

  @exports(payment_id,api_secret)
  Scenario: a new payment of {amount:uint} cents
    Creates a payment the way the shop does, with the API secret from Vault.

    When I read vault secret "secret/shop/payment" field "api_secret" into "api_secret"
    And the "Authorization" request header is "Bearer <<api_secret>>"
    And the request body is:
      """
      {"reference": "order-<<unique()>>", "amount_cents": <<amount>>, "currency": "EUR"}
      """
    And I request "/v1/payments" using HTTP POST
    Then the response code is 201
    And the response body contains JSON:
      """
      {"status": "open"}
      """
    And extract "id" from JSON as "payment_id"

  @imports(payment_id)
  Scenario: the customer pays with the card "{card:text}"
    Sends the card as the customer does: no secret.

    Given the request body is:
      """
      {"card": "<<card>>"}
      """
    When I request "/pay/<<payment_id>>" using HTTP POST

  Scenario: the card is taken for processing
    Checks that the provider answers before it has a result.

    Then the response code is 202

  @imports(payment_id,api_secret)
  Scenario: the payment becomes "{status:text}"
    Asks for the payment until it has this status.

    Given the "Authorization" request header is "Bearer <<api_secret>>"
    When I request "/v1/payments/<<payment_id>>" using HTTP GET
    Then I expect the next assertion to pass within 10 seconds
    And the response body contains JSON:
      """
      {"id": "<<payment_id>>", "status": "<<status>>"}
      """

  @imports(payment_id,api_secret)
  Scenario: the shop cancels the payment
    Closes the payment the way the shop does.

    Given the "Authorization" request header is "Bearer <<api_secret>>"
    When I request "/v1/payments/<<payment_id>>/cancel" using HTTP POST
    Then the response code is 200
    And the response body contains JSON:
      """
      {"status": "cancelled"}
      """

  Scenario: the payment takes no card
    Checks the refusal of a payment that is not open.

    Then the response code is 409
    And the response body contains JSON:
      """
      {"error": {"code": "not_open"}}
      """

  @imports(payment_id)
  Scenario: someone asks for the payment with a wrong API secret
    Asks for the payment as a stranger who guesses the secret.

    Given the "Authorization" request header is "Bearer wrong-secret"
    When I request "/v1/payments/<<payment_id>>" using HTTP GET

  @imports(payment_id)
  Scenario: the customer pays with another card "{card:text}"
    Tries until the provider has declined the card before and takes a new one.

    Given the request body is:
      """
      {"card": "<<card>>"}
      """
    When I request "/pay/<<payment_id>>" using HTTP POST
    Then I expect the next assertion to pass within 10 seconds
    And the response code is 202
