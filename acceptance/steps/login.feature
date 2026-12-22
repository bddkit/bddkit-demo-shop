Feature: Login steps

  Background:
    Given I use "shop" api

  # SRP-6a: the password stays with the client, only the proof is sent.
  @exports(login_id,login_A,login_M1,login_M2,login_sessionKey)
  @imports(customer_email,customer_password)
  Scenario: the customer sends a login proof
    Given the request body is:
      """
      {"email": "<<customer_email>>"}
      """
    When I request "/api/v1/auth/srp/start" using HTTP POST
    Then the response code is 200
    And extract "login_id" from JSON as "login_id"
    And extract "salt" from JSON as "salt"
    And extract "b" from JSON as "b"
    Given I use "shop" srp
    And I start an SRP login as "login"
    And I complete SRP login "login" for "<<customer_email>>" with password "<<customer_password>>" salt "<<salt>>" and "<<b>>"
    And the request body is:
      """
      {"login_id": "<<login_id>>", "a": "<<login_A>>", "m1": "<<login_M1>>"}
      """
    When I request "/api/v1/auth/srp/finish" using HTTP POST

  # `m2` is the shop's proof that it holds the verifier of this password.
  @exports(login_id,login_A,login_M1,login_sessionKey,session_id)
  @imports(customer_email,customer_password)
  Scenario: the customer logs in
    Given the customer sends a login proof
    Then the response code is 200
    And the response body contains JSON:
      """
      {"m2": "<<login_M2>>"}
      """
    And extract "session_id" from JSON as "session_id"

  @imports(customer_email)
  Scenario: the customer logs in with a wrong password
    Given set variable "customer_password" to "not the password"
    When the customer sends a login proof

  @imports(login_id,login_A,login_M1)
  Scenario: the customer sends the same login proof again
    Given the request body is:
      """
      {"login_id": "<<login_id>>", "a": "<<login_A>>", "m1": "<<login_M1>>"}
      """
    When I request "/api/v1/auth/srp/finish" using HTTP POST

  Scenario: the login is refused as invalid
    Then the response code is 401
    And the response body contains JSON:
      """
      {"error": {"code": "invalid_credentials"}}
      """

  Scenario: the login is refused because the address is not confirmed
    Then the response code is 403
    And the response body contains JSON:
      """
      {"error": {"code": "email_not_confirmed"}}
      """
