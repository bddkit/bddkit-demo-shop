@serial(outage)
Feature: The pages while Vault does not answer
  Vault is paused, not stopped: a stop would erase the keys of a dev-mode server. The guard process unpauses it when the scenario ends, passed or failed, or when `bddkit` itself is killed.

  Background:
    Given the shop is up
    And I start the "vault guard" process running "exec sh maintenance/guard.sh vault"
    And I expect the next assertion to pass within 10 seconds
    Then the "vault guard" process output contains "ready"

  Scenario Outline: The catalog works, and the account pages say to try again, <browser>
    Given I use "<browser>" browser
    And set variable "customer_email" to "ada-<<unique()>>@example.com"
    And set variable "customer_password" to "<<unique()>>-Lovelace"
    When I run the command "docker compose pause vault"
    Then the command exit code is 0

    # The catalog

    When I am on "/category/books"
    Then the page says "No. BK-"

    # Registration

    When I am on "/register"
    And I fill in "Email" with "<<customer_email>>"
    And I fill in "Name" with "Ada Lovelace"
    And I fill in "Phone" with "+371 20000000"
    And I fill in "Password" with "<<customer_password>>"
    And I press "Create account"
    Then the page says "We could not reach our vault. What you typed is still here"
    And the "Email" field should contain "<<customer_email>>"
    And the "Name" field should contain "Ada Lovelace"
    And the "Phone" field should contain "+371 20000000"
    And the "Password" field should contain "<<customer_password>>"
    And the page fits the window
    And the page has no accessibility violations
    When I run the command "docker compose unpause vault"
    Then the command exit code is 0
    When I press "Create account"
    Then the page says "Check your letters"

    # Login

    When the customer confirms the address with the code from the letter
    Then the address is confirmed
    When I run the command "docker compose pause vault"
    Then the command exit code is 0
    When I fill in "Password" with "<<customer_password>>"
    And I press "Log in"
    Then the page says "We could not reach our vault. What you typed is still here"
    And the "Email" field should contain "<<customer_email>>"
    And the "Password" field should contain "<<customer_password>>"
    And the page fits the window
    And the page has no accessibility violations
    When I run the command "docker compose unpause vault"
    Then the command exit code is 0
    When I press "Log in"
    Then the customer sees the profile

    # The profile

    When I run the command "docker compose pause vault"
    Then the command exit code is 0
    When I am on "/account"
    Then the page says "We could not read your account"
    And the page says "We could not reach our vault. Try again in a minute."
    And the page fits the window
    And the page has no accessibility violations
    When I run the command "docker compose unpause vault"
    Then the command exit code is 0
    When I press "Try again"
    Then the customer sees the profile

    Examples:
      | browser       |
      | desktop-light |
      | phone-dark    |

  Scenario Outline: A payment that arrives meanwhile ends on the paid order, <browser>
    The shop can neither read the order's address nor prepare its letter. The order page keeps asking, and the provider delivers the payment again.

    Given I use "<browser>" browser
    And a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And I put the product "zephyr-handbook" into the cart
    When the customer orders the cart
    Then the order is placed
    When I run the command "docker compose pause vault"
    Then the command exit code is 0
    When the customer pays with the card "4242424242424242"
    Then the card is taken for processing
    # A failed poll takes a screenshot, which hangs for 10 seconds while the browser changes sites.
    Given I expect the next assertion to pass within "30" seconds
    Then I should be on "https://local-demo-shop.bddkit.dev/orders/<<order_id>>"
    Given I expect the next assertion to pass within "30" seconds
    Then the "main" element should contain "If you have just paid, your payment is not lost. This page asks again by itself."
    And the page fits the window
    And the page has no accessibility violations
    And I should have "orders" with "id: <<order_id>>, status: awaiting_payment"
    When I run the command "docker compose unpause vault"
    Then the command exit code is 0
    And the order becomes "paid"

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |
