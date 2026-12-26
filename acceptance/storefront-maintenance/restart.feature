@serial(outage)
Feature: The pages after a restart of the shop
  Sessions live in the memory of the shop, so a restart ends every one of them.

  Background:
    Given the shop is up

  Scenario Outline: The customer logs in again and is back at the checkout, <browser>
    Given I use "<browser>" browser
    And a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And I put the product "zephyr-handbook" into the cart
    When I am on "/checkout"
    Then the page shows the heading "Checkout"
    When the customer fills in the delivery address
    And I run the command "docker compose restart shop"
    Then the command exit code is 0
    # The first requests may be refused while the shop starts.
    When I run the command "curl -fsS --retry 20 --retry-delay 1 --retry-all-errors http://127.0.0.1:8080/healthz"
    Then the command exit code is 0
    When I press "Place order and pay"
    Then the page says "Your session has ended. Log in again to return to your checkout."
    And I should be on "https://local-demo-shop.bddkit.dev/checkout"
    And the page fits the window
    And the page has no accessibility violations
    When the customer fills in the login form
    Then the page says "Delivery address"
    And I should be on "https://local-demo-shop.bddkit.dev/checkout"
    And the "Full name" field should contain "Ada Lovelace"
    And the "Address" field should contain "12 Brivibas iela"

    Examples:
      | browser       |
      | desktop-light |
      | phone-dark    |
