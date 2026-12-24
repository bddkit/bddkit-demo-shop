@serial(maintenance)
Feature: The shop while Vault does not answer

  Vault is paused, not stopped: a stop would erase the keys of a dev-mode server. Each pause holds one request or one delivery of the payment provider, and the order or the answer is asserted after the unpause. A step that fails inside a pause still cannot leave Vault paused: the guard process unpauses it when the scenario ends, passed or failed, or when `bddkit` itself is killed.

  Scenario: Registration is refused, the catalog works, and registration works again
    An outage of Vault stops only what needs Vault.

    # Safety net
    # A background process unpauses Vault if the scenario fails while Vault is paused.

    Given I start the "vault guard" process running "exec sh acceptance/maintenance/guard.sh vault"
    And I expect the next assertion to pass within 10 seconds
    Then the "vault guard" process output contains "ready"

    # Registration while Vault does not answer

    Given the request body is:
      """
      {"email": "paused-<<unique()>>@example.com", "name": "Ada Lovelace", "phone": "+371 20000000", "salt": "00ff", "verifier": "1234abcd"}
      """
    When I run the command "docker compose pause vault"
    Then the command exit code is 0
    When I request "/api/v1/customers" using HTTP POST
    And I run the command "docker compose unpause vault"
    Then the command exit code is 0
    And the response code is 503
    And the response body contains JSON:
      """
      {"error": {"code": "vault_unavailable"}}
      """

    # The catalog while Vault does not answer

    When I run the command "docker compose pause vault"
    Then the command exit code is 0
    When I request "/api/v1/products" using HTTP GET
    And I run the command "docker compose unpause vault"
    Then the command exit code is 0
    And the response code is 200
    And 200 products are found

    # After the outage
    # Registration, with its 201, once Vault is back.

    Given a registered customer

  Scenario: A payment that arrives while Vault is paused is not lost
    The shop cannot prepare the letter, so it refuses the webhook, and the provider's retry pays the order.

    # Safety net

    Given I start the "vault guard" process running "exec sh acceptance/maintenance/guard.sh vault"
    And I expect the next assertion to pass within 10 seconds
    Then the "vault guard" process output contains "ready"

    # An order that waits for its payment

    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer puts 1 of "BK-035" into the cart
    When the customer orders the cart
    Then the order is placed

    # The payment arrives while Vault does not answer

    Given I start the "provider log" process running "exec docker compose logs -f --no-color payment-provider"
    When I run the command "docker compose pause vault"
    Then the command exit code is 0
    When the customer pays with the card "4242424242424242"
    Then the card is taken for processing
    And I expect the next assertion to pass within 15 seconds
    And the "provider log" process output contains "delivery <<payment_id>> payment.paid: 503"

    # After the outage

    When I run the command "docker compose unpause vault"
    Then the command exit code is 0
    And the order becomes "paid"
    And the letter of the paid order lists 1 of "BK-035", "54.90" EUR in all
