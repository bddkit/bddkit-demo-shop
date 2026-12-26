Feature: Cart steps

  Background:
    Every request of these steps goes to the shop.

    Given I use "shop" api

  @exports(cart_secret)
  Scenario: a guest puts {quantity:uint} of "{sku:text}" into a new cart
    The first item of a guest. The shop answers with the token of the new cart.

    Given the request body is:
      """
      {"quantity": <<quantity>>}
      """
    When I request "/api/v1/cart/items/<<sku>>" using HTTP PUT
    Then the response code is 200
    And extract "X-Cart-Token" from response header as "cart_secret"

  @imports(cart_secret)
  Scenario: the guest puts {quantity:uint} of "{sku:text}" into the cart
    Sets the quantity of one item in the guest's cart.

    Given the "X-Cart-Token" request header is "<<cart_secret>>"
    Given the request body is:
      """
      {"quantity": <<quantity>>}
      """
    When I request "/api/v1/cart/items/<<sku>>" using HTTP PUT
    Then the response code is 200

  @exports(cart_secret)
  Scenario: a guest fills a new cart with 50 different items
    One of each from "EL-001" to "EL-050".

    Given a guest puts 1 of "EL-001" into a new cart
    And the guest puts 1 of "EL-002" into the cart
    And the guest puts 1 of "EL-003" into the cart
    And the guest puts 1 of "EL-004" into the cart
    And the guest puts 1 of "EL-005" into the cart
    And the guest puts 1 of "EL-006" into the cart
    And the guest puts 1 of "EL-007" into the cart
    And the guest puts 1 of "EL-008" into the cart
    And the guest puts 1 of "EL-009" into the cart
    And the guest puts 1 of "EL-010" into the cart
    And the guest puts 1 of "EL-011" into the cart
    And the guest puts 1 of "EL-012" into the cart
    And the guest puts 1 of "EL-013" into the cart
    And the guest puts 1 of "EL-014" into the cart
    And the guest puts 1 of "EL-015" into the cart
    And the guest puts 1 of "EL-016" into the cart
    And the guest puts 1 of "EL-017" into the cart
    And the guest puts 1 of "EL-018" into the cart
    And the guest puts 1 of "EL-019" into the cart
    And the guest puts 1 of "EL-020" into the cart
    And the guest puts 1 of "EL-021" into the cart
    And the guest puts 1 of "EL-022" into the cart
    And the guest puts 1 of "EL-023" into the cart
    And the guest puts 1 of "EL-024" into the cart
    And the guest puts 1 of "EL-025" into the cart
    And the guest puts 1 of "EL-026" into the cart
    And the guest puts 1 of "EL-027" into the cart
    And the guest puts 1 of "EL-028" into the cart
    And the guest puts 1 of "EL-029" into the cart
    And the guest puts 1 of "EL-030" into the cart
    And the guest puts 1 of "EL-031" into the cart
    And the guest puts 1 of "EL-032" into the cart
    And the guest puts 1 of "EL-033" into the cart
    And the guest puts 1 of "EL-034" into the cart
    And the guest puts 1 of "EL-035" into the cart
    And the guest puts 1 of "EL-036" into the cart
    And the guest puts 1 of "EL-037" into the cart
    And the guest puts 1 of "EL-038" into the cart
    And the guest puts 1 of "EL-039" into the cart
    And the guest puts 1 of "EL-040" into the cart
    And the guest puts 1 of "EL-041" into the cart
    And the guest puts 1 of "EL-042" into the cart
    And the guest puts 1 of "EL-043" into the cart
    And the guest puts 1 of "EL-044" into the cart
    And the guest puts 1 of "EL-045" into the cart
    And the guest puts 1 of "EL-046" into the cart
    And the guest puts 1 of "EL-047" into the cart
    And the guest puts 1 of "EL-048" into the cart
    And the guest puts 1 of "EL-049" into the cart
    And the guest puts 1 of "EL-050" into the cart

  @imports(cart_secret)
  Scenario: the guest removes "{sku:text}" from the cart
    Takes one item out.

    Given the "X-Cart-Token" request header is "<<cart_secret>>"
    When I request "/api/v1/cart/items/<<sku>>" using HTTP DELETE
    Then the response code is 200

  @imports(cart_secret)
  Scenario: the guest opens the cart
    Asks for the guest's cart. The answer is checked by the next step.

    Given the "X-Cart-Token" request header is "<<cart_secret>>"
    When I request "/api/v1/cart" using HTTP GET

  Scenario: someone opens the cart without a token
    Asks for a cart as a stranger.

    When I request "/api/v1/cart" using HTTP GET

  @imports(session_id,login_sessionKey)
  Scenario: the customer opens the cart
    Asks for the customer's cart with a signed request.

    Given I sign the next request with Hawk id "<<session_id>>" and key "<<login_sessionKey>>"
    When I request "/api/v1/cart" using HTTP GET

  @imports(session_id,login_sessionKey)
  Scenario: the customer puts {quantity:uint} of "{sku:text}" into the cart
    Sets the quantity of one item in the customer's cart.

    Given the request body is:
      """
      {"quantity": <<quantity>>}
      """
    Given I sign the next request with Hawk id "<<session_id>>" and key "<<login_sessionKey>>"
    When I request "/api/v1/cart/items/<<sku>>" using HTTP PUT
    Then the response code is 200

  @imports(session_id,login_sessionKey,cart_secret)
  Scenario: the customer takes over the guest's cart
    Moves the guest's cart into the customer's. The answer is checked by the next step.

    Given the request body is:
      """
      {"token": "<<cart_secret>>"}
      """
    Given I sign the next request with Hawk id "<<session_id>>" and key "<<login_sessionKey>>"
    When I request "/api/v1/cart/merge" using HTTP POST

  @imports(session_id,cart_secret)
  Scenario: someone signs a change of the guest's cart with another key
    A request with a bad signature, though it names the guest's cart.

    Given set variable "login_sessionKey" to "0000000000000000000000000000000000000000000000000000000000000000"
    And the "X-Cart-Token" request header is "<<cart_secret>>"
    Given the request body is:
      """
      {"quantity": 2}
      """
    Given I sign the next request with Hawk id "<<session_id>>" and key "<<login_sessionKey>>"
    When I request "/api/v1/cart/items/BK-035" using HTTP PUT

  Scenario: a guest asks for {quantity:uint} of "{sku:text}"
    A change without a token that may be refused. The answer is checked by the next step.

    Given the request body is:
      """
      {"quantity": <<quantity>>}
      """
    When I request "/api/v1/cart/items/<<sku>>" using HTTP PUT

  Scenario: the cart takes over the items
    Checks that the merge was accepted.

    Then the response code is 200

  Scenario: the cart holds {quantity:uint} of "{sku:text}"
    Checks one item of the answered cart.

    Then the response code is 200
    And the response body contains JSON:
      """
      {"items": [{"sku": "<<sku>>", "quantity": <<quantity>>}]}
      """

  Scenario: the cart holds no "{sku:text}"
    Checks that the answered cart lacks the item.

    Then the response code is 200
    And the JSON node "items[sku='<<sku>>']" should not exist

  Scenario: the cart holds 50 different items
    Checks that the answered cart is full.

    Then the response code is 200
    And the JSON node "items" should have 50 elements

  Scenario: the cart is empty
    Checks that there is nothing in the answered cart.

    Then the response code is 200
    And the JSON node "items" should have 0 elements
    And the response body contains JSON:
      """
      {"items_cents": 0, "delivery_cents": 0, "total_cents": 0, "vat_cents": 0, "currency": "EUR"}
      """

  Scenario: the cart costs {items:uint} cents, delivery {delivery:uint} cents, {total:uint} cents in all with {vat:uint} cents VAT
    Checks the amounts of the answered cart.

    Then the response code is 200
    And the response body contains JSON:
      """
      {
        "items_cents": <<items>>,
        "delivery_cents": <<delivery>>,
        "total_cents": <<total>>,
        "vat_cents": <<vat>>,
        "currency": "EUR"
      }
      """

  Scenario: the cart refuses an unknown product
    Checks the refusal of a SKU that is not in the catalog.

    Then the response code is 404
    And the response body contains JSON:
      """
      {"error": {"code": "product_not_found"}}
      """

  Scenario: the cart refuses the quantity
    Checks the refusal of a quantity outside 1 to 10.

    Then the response code is 422
    And the response body contains JSON:
      """
      {"error": {"code": "invalid_quantity"}}
      """

  Scenario: there is no such cart
    Checks the refusal of a token that names no cart.

    Then the response code is 404
    And the response body contains JSON:
      """
      {"error": {"code": "cart_not_found"}}
      """

  Scenario: the cart shows "{sku:text}" as "{slug:text}" in size "{size:text}" and color "{color:text}"
    Checks that an item says which product and variant it is.

    Then the response body contains JSON:
      """
      {"items": [{"sku": "<<sku>>", "slug": "<<slug>>", "attributes": {"size": "<<size>>", "color": "<<color>>"}}]}
      """

  Scenario: the merge dropped only "{sku:text}"
    Checks which items did not fit.

    Then the response body contains JSON:
      """
      {"dropped": [{"sku": "<<sku>>"}]}
      """
    And the JSON node "dropped" should have 1 elements
