@serial(outage)
Feature: The pages while the payment provider does not answer
  A paused provider takes a connection and never answers. The guard process unpauses it when the scenario ends, passed or failed, or when `bddkit` itself is killed.

  Background:
    Given the shop is up
    And I start the "provider guard" process running "exec sh maintenance/guard.sh payment-provider"
    And I expect the next assertion to pass within 10 seconds
    Then the "provider guard" process output contains "ready"

  Scenario Outline: A checkout keeps the cart and the address, and works again, <browser>
    Given I use "<browser>" browser
    And a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And I put the product "zephyr-handbook" into the cart
    When I am on "/checkout"
    Then the page shows the heading "Checkout"
    When the customer fills in the delivery address
    And I run the command "docker compose pause payment-provider"
    Then the command exit code is 0
    When I press "Place order and pay"
    Then the page says "The payment provider does not answer. Nothing was ordered and your cart is as it was."
    And the "Full name" field should contain "Ada Lovelace"
    And the "Address" field should contain "12 Brivibas iela"
    And the "header" element should contain "Cart (1)"
    And the page fits the window
    And the page has no accessibility violations
    When I run the command "docker compose unpause payment-provider"
    Then the command exit code is 0
    When I press "Place order and pay"
    Then the order is placed

    Examples:
      | browser       |
      | desktop-light |
      | phone-dark    |

  Scenario Outline: A card that gets no answer can be sent again, <browser>
    Given I use "<browser>" browser
    And a payment of 1000 cents that returns to "/cart"
    And I open the page of the payment
    And the page says "10.00 EUR"
    When I run the command "docker compose pause payment-provider"
    Then the command exit code is 0
    When I fill in "Card number" with "4242424242424242"
    And I press "Pay 10.00 EUR"
    Given I expect the next assertion to pass within "20" seconds
    Then the "main" element should contain "Tollgate Pay did not answer. Try again."
    And the "Card number" field should contain "4242424242424242"
    And the "main button" element should contain "Pay 10.00 EUR"
    And the page fits the window
    And the page has no accessibility violations
    When I run the command "docker compose unpause payment-provider"
    Then the command exit code is 0
    When I press "Pay 10.00 EUR"
    # The provider may also have taken the first card after the unpause, so the page can end in two ways. The payment ends in one.
    Given I use "payment" api
    When I request "/pay/<<payment_id>>/status" using HTTP GET
    And I expect the next assertion to pass within 10 seconds
    Then the response body contains JSON:
      """
      {"status": "paid"}
      """
    Given I use "shop" api

    Examples:
      | browser       |
      | desktop-light |
      | phone-dark    |

  Scenario Outline: The page says that the provider stopped answering while it checks a card, <browser>
    Given I use "<browser>" browser
    And a payment of 1000 cents that returns to "/cart"
    And I open the page of the payment
    And the page says "10.00 EUR"
    When I fill in "Card number" with "4242424242424242"
    # The result comes half a second after the card. The script holds the page's questions about it until the provider is paused.
    And I execute the script "return new Promise((done) => { const send = window.fetch; const held = new Promise((release) => { window.release = release; }); window.fetch = (url, init) => init?.method === 'POST' ? send(url, init).then((answer) => { done(String(answer.status)); return answer; }) : held.then(() => send(url, init)); document.querySelector('main button').click(); })"
    Then variable "script_result" should be equal to "202"
    When I run the command "docker compose pause payment-provider"
    Then the command exit code is 0
    When I execute the script "window.release()"
    Given I expect the next assertion to pass within "20" seconds
    Then the "main" element should contain "Tollgate Pay has your card but is not answering. Do not pay again: this page keeps asking."
    And the "main button" element should contain "Checking the card"
    And the page fits the window
    And the page has no accessibility violations
    When I run the command "docker compose unpause payment-provider"
    Then the command exit code is 0
    # A failed poll takes a screenshot, which hangs for 10 seconds while the browser changes sites.
    Given I expect the next assertion to pass within "30" seconds
    Then I should be on "https://local-demo-shop.bddkit.dev/cart"

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |
