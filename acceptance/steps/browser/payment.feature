Feature: Payment page steps

  The pages of the payment provider, in the browser.

  @exports(payment_id,api_secret)
  Scenario: a payment of {amount:uint} cents that returns to "{path:text}"
    Creates a payment the way the shop does, with the API secret from Vault.

    When I read vault secret "secret/shop/payment" field "api_secret" into "api_secret"
    Given I use "payment" api
    And the "Authorization" request header is "Bearer <<api_secret>>"
    And the request body is:
      """
      {"reference": "order-<<unique()>>", "amount_cents": <<amount>>, "currency": "EUR", "return_url": "https://local-demo-shop.bddkit.dev<<path>>"}
      """
    When I request "/v1/payments" using HTTP POST
    Then the response code is 201
    And extract "id" from JSON as "payment_id"
    Given I use "shop" api

  @imports(payment_id,api_secret)
  Scenario: the shop closes the payment
    Closes the payment the way the shop does when an order is cancelled.

    Given I use "payment" api
    And the "Authorization" request header is "Bearer <<api_secret>>"
    When I request "/v1/payments/<<payment_id>>/cancel" using HTTP POST
    Then the response code is 200
    Given I use "shop" api

  @imports(payment_id)
  Scenario: I open the page of the payment
    Opens the provider's page, as the shop's redirect does.

    Given I am on "https://local-demo-pay.bddkit.dev/pay/<<payment_id>>"
