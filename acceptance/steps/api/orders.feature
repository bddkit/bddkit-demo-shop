Feature: Order steps

  Background:
    Every request of these steps goes to the shop.

    Given I use "shop" api

  @imports(session_id,login_sessionKey)
  Scenario: the customer orders the cart
    Places an order for everything in the cart, to one delivery address. The answer is checked by the next step.

    Given the request body is:
      """
      {
        "address": {
          "recipient": "Ada Lovelace",
          "line1": "12 Brivibas iela",
          "line2": "flat 7",
          "city": "Riga",
          "postcode": "LV-1010",
          "country": "LV"
        }
      }
      """
    Given I sign the next request with Hawk id "<<session_id>>" and key "<<login_sessionKey>>"
    When I request "/api/v1/orders" using HTTP POST

  Scenario: a guest orders the cart
    Tries to order without a session.

    Given the request body is:
      """
      {"address": {"recipient": "Ada Lovelace", "line1": "12 Brivibas iela", "city": "Riga", "postcode": "LV-1010", "country": "LV"}}
      """
    When I request "/api/v1/orders" using HTTP POST

  @exports(order_id,payment_id)
  Scenario: the order is placed
    Checks the accepted order: it waits for the payment and says where to pay.

    Then the response code is 201
    And the response body contains JSON:
      """
      {"status": "awaiting_payment", "currency": "EUR"}
      """
    And the JSON node "payment_url" should exist
    And the JSON node "expires_at" should exist
    And extract "id" from JSON as "order_id"
    And extract "payment_url" from JSON as "payment_url"
    And extract "/pay/([^/]+)$" from variable "payment_url" as "payment_id"

  Scenario: the order costs {items:uint} cents, delivery {delivery:uint} cents, {total:uint} cents in all with {vat:uint} cents VAT
    Checks the amounts of the answered order.

    Then the response body contains JSON:
      """
      {
        "items_cents": <<items>>,
        "delivery_cents": <<delivery>>,
        "total_cents": <<total>>,
        "vat_cents": <<vat>>,
        "currency": "EUR"
      }
      """

  Scenario: the order holds {quantity:uint} of "{sku:text}"
    Checks one item of the answered order.

    Then the response body contains JSON:
      """
      {"items": [{"sku": "<<sku>>", "quantity": <<quantity>>}]}
      """

  @imports(order_id,session_id,login_sessionKey)
  Scenario: the customer opens the order
    Asks for one order with a signed request.

    Given I sign the next request with Hawk id "<<session_id>>" and key "<<login_sessionKey>>"
    When I request "/api/v1/orders/<<order_id>>" using HTTP GET

  Scenario: the order is shown with its address
    Checks that the address came back as it was given.

    Then the response code is 200
    And the response body contains JSON:
      """
      {
        "status": "awaiting_payment",
        "address": {
          "recipient": "Ada Lovelace",
          "line1": "12 Brivibas iela",
          "line2": "flat 7",
          "city": "Riga",
          "postcode": "LV-1010",
          "country": "LV"
        }
      }
      """

  @imports(session_id,login_sessionKey)
  Scenario: the customer lists the orders
    Asks for the customer's orders with a signed request.

    Given I sign the next request with Hawk id "<<session_id>>" and key "<<login_sessionKey>>"
    When I request "/api/v1/orders" using HTTP GET

  @imports(order_id)
  Scenario: the list shows the order first, without an address
    Checks the newest entry of the list.

    Then the response code is 200
    And extract "items[0].id" from JSON as "first_order"
    And variable "first_order" should be equal to "<<order_id>>"
    And the JSON node "items[0].address" should not exist

  Scenario: the order is refused because the cart is empty
    Checks the refusal of an order without items.

    Then the response code is 409
    And the response body contains JSON:
      """
      {"error": {"code": "cart_empty"}}
      """

  Scenario: the order is refused because "{sku:text}" is sold out
    Checks the refusal of an order for more than there is, which names the item.

    Then the response code is 409
    And the response body contains JSON:
      """
      {"error": {"code": "out_of_stock", "skus": ["<<sku>>"]}}
      """

  Scenario: there is no such order
    Checks the refusal of an order that is not the caller's.

    Then the response code is 404
    And the response body contains JSON:
      """
      {"error": {"code": "order_not_found"}}
      """

  Scenario: the order is refused because the payment provider is unavailable
    Checks the refusal while the provider does not answer.

    Then the response code is 503
    And the response body contains JSON:
      """
      {"error": {"code": "payment_unavailable"}}
      """

  @imports(order_id,session_id,login_sessionKey)
  Scenario: the order becomes "{status:text}"
    Asks for the order until it has this status.

    Given I sign the next request with Hawk id "<<session_id>>" and key "<<login_sessionKey>>"
    When I request "/api/v1/orders/<<order_id>>" using HTTP GET
    Then I expect the next assertion to pass within 30 seconds
    And the response body contains JSON:
      """
      {"id": "<<order_id>>", "status": "<<status>>"}
      """

  @imports(order_id,customer_email)
  Scenario: the letter of the paid order lists {quantity:uint} of "{sku:text}", "{total:text}" EUR in all
    Reads the letter about the payment and checks what it says.

    Given I use "mailpit" api
    And the query parameter "query" is "to:<<customer_email>> subject:paid"
    When I request "/api/v1/search" using HTTP GET
    And I expect the next assertion to pass within 10 seconds
    Then the JSON node "messages" should have at least 1 elements
    And extract "messages[0].ID" from JSON as "order_letter"
    When I request "/api/v1/message/<<order_letter>>" using HTTP GET
    Then the response code is 200
    And extract "Text" from JSON as "letter_text"
    And variable "letter_text" should contain "<<order_id>>"
    And variable "letter_text" should contain "<<quantity>> x <<sku>> "
    And variable "letter_text" should contain "Total: <<total>> EUR"
    And variable "letter_text" should contain "12 Brivibas iela"
    And variable "letter_text" should contain "LV-1010 Riga"

  @imports(order_id,session_id,login_sessionKey)
  Scenario: the customer cancels the order
    Asks to cancel the order with a signed request. The answer is checked by the next step.

    Given I sign the next request with Hawk id "<<session_id>>" and key "<<login_sessionKey>>"
    When I request "/api/v1/orders/<<order_id>>/cancel" using HTTP POST

  @imports(order_id)
  Scenario: the order is cancelled
    Checks that the cancel was accepted.

    Then the response code is 200
    And the response body contains JSON:
      """
      {"id": "<<order_id>>", "status": "cancelled"}
      """

  Scenario: the order is refused because it is not open
    Checks the refusal of a change of a paid or expired order.

    Then the response code is 409
    And the response body contains JSON:
      """
      {"error": {"code": "order_not_open"}}
      """

  @imports(session_id,login_sessionKey)
  Scenario: the customer orders the cart for {total:uint} cents
    Places an order and says which amount the customer saw. The answer is checked by the next step.

    Given the request body is:
      """
      {
        "address": {"recipient": "Ada Lovelace", "line1": "12 Brivibas iela", "city": "Riga", "postcode": "LV-1010", "country": "LV"},
        "total_cents": <<total>>
      }
      """
    Given I sign the next request with Hawk id "<<session_id>>" and key "<<login_sessionKey>>"
    When I request "/api/v1/orders" using HTTP POST

  Scenario: the order is refused because the cart changed
    Checks the refusal of an order for an amount that is out of date.

    Then the response code is 409
    And the response body contains JSON:
      """
      {"error": {"code": "cart_changed"}}
      """

  Scenario: the order shows "{sku:text}" as "{slug:text}" in size "{size:text}" and color "{color:text}"
    Checks that an item of the order says which product and variant it is.

    Then the response body contains JSON:
      """
      {"items": [{"sku": "<<sku>>", "slug": "<<slug>>", "attributes": {"size": "<<size>>", "color": "<<color>>"}}]}
      """
