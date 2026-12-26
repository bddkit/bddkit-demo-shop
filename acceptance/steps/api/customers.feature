Feature: Customer steps

  Background:
    Every request of these steps goes to the shop.

    Given I use "shop" api

  @exports(customer_id,customer_email,customer_password)
  Scenario: a registered customer
    Registers a new customer with a unique address. The address is not confirmed yet.

    # A unique address and password, so that runs do not collide.
    Given set variable "customer_email" to "ada-<<unique()>>@example.com"
    And set variable "customer_password" to "<<unique()>>-Lovelace"
    And I use "shop" srp
    # The shop never receives the password, only the salt and the SRP verifier.
    And I generate an SRP verifier for "<<customer_email>>" with password "<<customer_password>>" as "registration"
    And the request body is:
      """
      {
        "email": "<<customer_email>>",
        "name": "Ada Lovelace",
        "phone": "+371 20000000",
        "salt": "<<registration_salt>>",
        "verifier": "<<registration_verifier>>"
      }
      """
    When I request "/api/v1/customers" using HTTP POST
    Then the response code is 201
    And the response body contains JSON:
      """
      {"status": "pending"}
      """
    And extract "id" from JSON as "customer_id"

  @imports(customer_email)
  Scenario: someone registers with the same address
    Another person tries to register with the customer's address.

    Given the request body is:
      """
      {
        "email": "<<customer_email>>",
        "name": "Charles Babbage",
        "phone": "+371 20000001",
        "salt": "00ff",
        "verifier": "1234abcd"
      }
      """
    When I request "/api/v1/customers" using HTTP POST

  Scenario: the address is reported as taken
    Checks the refusal of a second registration.

    Then the response code is 409
    And the response body contains JSON:
      """
      {"error": {"code": "email_taken"}}
      """

  @exports(code)
  @imports(customer_email)
  Scenario: the customer reads the code from the letter
    Takes the confirmation code from the latest letter to the customer.

    Given I use "mailpit" api
    And the query parameter "query" is "to:<<customer_email>>"
    # Mailpit lists the newest letter first. The letter may take a moment to arrive.
    When I request "/api/v1/search" using HTTP GET
    And I expect the next assertion to pass within 10 seconds
    Then the JSON node "messages" should have at least 1 elements
    And extract "messages[0].ID" from JSON as "letter"
    When I request "/api/v1/message/<<letter>>" using HTTP GET
    Then the response code is 200
    And extract "Text" from JSON as "text"
    # The code is six digits.
    And extract "\b(\d{6})\b" from variable "text" as "code"
    # Back to the shop for the steps that follow.
    Given I use "shop" api

  @imports(customer_email,code)
  Scenario: the customer enters the code
    Sends the code that was read before.

    Given the request body is:
      """
      {"email": "<<customer_email>>", "code": "<<code>>"}
      """
    When I request "/api/v1/customers/confirm" using HTTP POST

  @imports(customer_email)
  Scenario: the customer confirms the address with the code from the letter
    Reads the code and enters it.

    Given the customer reads the code from the letter
    When the customer enters the code

  @imports(customer_email)
  Scenario: the customer enters a wrong code
    Sends a code that cannot be right.

    # Not six digits, so it can never be the code of the letter.
    Given set variable "code" to "wrong!"
    When the customer enters the code

  @imports(customer_email)
  Scenario: the customer uses up every attempt
    Enters a wrong code five times, the limit of one code.

    Given the customer enters a wrong code
    And the code is refused as wrong
    And the customer enters a wrong code
    And the code is refused as wrong
    And the customer enters a wrong code
    And the code is refused as wrong
    And the customer enters a wrong code
    And the code is refused as wrong
    And the customer enters a wrong code
    And the code is refused as wrong

  @imports(customer_email)
  Scenario: the customer asks for a new code
    Asks for another code and waits for its letter.

    Given the request body is:
      """
      {"email": "<<customer_email>>"}
      """
    When I request "/api/v1/customers/resend-code" using HTTP POST
    Then the response code is 202
    Given I use "mailpit" api
    And the query parameter "query" is "to:<<customer_email>>"
    # Waits for the second letter, so that the next read finds the new code.
    When I request "/api/v1/search" using HTTP GET
    And I expect the next assertion to pass within 10 seconds
    Then the JSON node "messages" should have at least 2 elements
    Given I use "shop" api

  Scenario: the address is confirmed
    Checks that the confirmation was accepted.

    Then the response code is 204

  Scenario: the code is refused as wrong
    Checks the refusal of a wrong code.

    Then the response code is 422
    And the response body contains JSON:
      """
      {"error": {"code": "code_invalid"}}
      """

  Scenario: the code is refused as expired
    Checks the refusal of an old code.

    Then the response code is 422
    And the response body contains JSON:
      """
      {"error": {"code": "code_expired"}}
      """

  Scenario: the code is refused because no attempts are left
    Checks the refusal after too many mistakes.

    Then the response code is 422
    And the response body contains JSON:
      """
      {"error": {"code": "attempts_exceeded"}}
      """
