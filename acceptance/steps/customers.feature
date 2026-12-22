Feature: Customer steps

  Background:
    Given I use "shop" api

  @exports(customer_id,customer_email,customer_password)
  Scenario: a registered customer
    Given set variable "customer_email" to "ada-<<unique()>>@example.com"
    And set variable "customer_password" to "<<unique()>>-Lovelace"
    And I use "shop" srp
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
    Then the response code is 409
    And the response body contains JSON:
      """
      {"error": {"code": "email_taken"}}
      """

  # Mailpit lists the newest letter first.
  @exports(code)
  @imports(customer_email)
  Scenario: the customer reads the code from the letter
    Given I use "mailpit" api
    And the query parameter "query" is "to:<<customer_email>>"
    When I request "/api/v1/search" using HTTP GET
    And I expect the next assertion to pass within 10 seconds
    Then the JSON node "messages" should have at least 1 elements
    And extract "messages[0].ID" from JSON as "letter"
    When I request "/api/v1/message/<<letter>>" using HTTP GET
    Then the response code is 200
    And extract "Text" from JSON as "text"
    And extract "\b(\d{6})\b" from variable "text" as "code"
    Given I use "shop" api

  @imports(customer_email,code)
  Scenario: the customer enters the code
    Given the request body is:
      """
      {"email": "<<customer_email>>", "code": "<<code>>"}
      """
    When I request "/api/v1/customers/confirm" using HTTP POST

  @imports(customer_email)
  Scenario: the customer confirms the address with the code from the letter
    Given the customer reads the code from the letter
    When the customer enters the code

  # Not six digits, so it can never be the code of the letter.
  @imports(customer_email)
  Scenario: the customer enters a wrong code
    Given set variable "code" to "wrong!"
    When the customer enters the code

  @imports(customer_email)
  Scenario: the customer uses up every attempt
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

  # Waits for the second letter, so that the next read finds the new code.
  @imports(customer_email)
  Scenario: the customer asks for a new code
    Given the request body is:
      """
      {"email": "<<customer_email>>"}
      """
    When I request "/api/v1/customers/resend-code" using HTTP POST
    Then the response code is 202
    Given I use "mailpit" api
    And the query parameter "query" is "to:<<customer_email>>"
    When I request "/api/v1/search" using HTTP GET
    And I expect the next assertion to pass within 10 seconds
    Then the JSON node "messages" should have at least 2 elements
    Given I use "shop" api

  Scenario: the address is confirmed
    Then the response code is 204

  Scenario: the code is refused as wrong
    Then the response code is 422
    And the response body contains JSON:
      """
      {"error": {"code": "code_invalid"}}
      """

  Scenario: the code is refused as expired
    Then the response code is 422
    And the response body contains JSON:
      """
      {"error": {"code": "code_expired"}}
      """

  Scenario: the code is refused because no attempts are left
    Then the response code is 422
    And the response body contains JSON:
      """
      {"error": {"code": "attempts_exceeded"}}
      """
