Feature: Order steps

  The customer's steps of the purchase, by clicks. The page shows a status in plain words, so each status has a step of its own.

  Scenario: the customer orders the cart
    Opens the checkout, types the address and places the order.

    When I am on "/checkout"
    Then the page shows the heading "Checkout"
    When the customer fills in the delivery address
    And I press "Place order and pay"

  @exports(order_id)
  Scenario: the order is placed
    Waits for the provider's page, whose reference is the order number.

    # The page before has a "main" too, which goes stale while it is read: wait for an element of the provider's page only.
    # A failed poll takes a screenshot, which hangs for 10 seconds while the browser changes sites.
    Given I expect the next assertion to pass within "30" seconds
    Then the "main p.mute" element should contain "Order reference"
    When I read the "main p.mute" element text as "reference"
    And extract "^Order reference (.+)$" from variable "reference" as "order_id"

  @exports(pay_status)
  Scenario: the customer pays with the card "{card:text}"
    Types the card on the provider's page and presses the button. The script notes what the provider answers to the card: the page shows the wait for half a second only.

    When I fill in "Card number" with "<<card>>"
    And I execute the script "return new Promise((done) => { const send = window.fetch; window.fetch = (url, init) => send(url, init).then((answer) => { if (init?.method === 'POST') done(String(answer.status)); return answer; }); document.querySelector('main button').click(); })"
    And set variable "pay_status" to "<<script_result>>"

  @imports(pay_status)
  Scenario: the card is taken for processing
    Checks the provider's answer to the card.

    Then variable "pay_status" should be equal to "202"

  @exports(pay_status)
  Scenario: the customer pays with another card "{card:text}"
    Follows the link to pay again from the order's page.

    When I follow "Pay"
    # A failed poll takes a screenshot, which hangs for 10 seconds while the browser changes sites.
    Then I expect the next assertion to pass within "30" seconds
    And the "main p.mute" element should contain "Order reference"
    Given the customer pays with the card "<<card>>"

  @imports(order_id)
  Scenario: the order becomes "awaiting_payment"
    After a decline: the provider's page says so, and the way back leads to the order.

    Then the page says "The card was declined"
    When I follow "Back to the shop"
    # A failed poll takes a screenshot, which hangs for 10 seconds while the browser changes sites.
    Then I expect the next assertion to pass within "30" seconds
    And I should be on "https://local-demo-shop.bddkit.dev/orders/<<order_id>>"
    And I expect the next assertion to pass within "30" seconds
    And the "main .status" element should contain "Awaiting payment"

  @imports(order_id)
  Scenario: the order becomes "paid"
    The provider brings the customer back to the order, which changes when the shop has heard of the payment.

    # A failed poll takes a screenshot, which hangs for 10 seconds while the browser changes sites.
    Given I expect the next assertion to pass within "30" seconds
    Then I should be on "https://local-demo-shop.bddkit.dev/orders/<<order_id>>"
    And I expect the next assertion to pass within "30" seconds
    And the "main .status" element should contain "Paid"
