Feature: Login steps

  Background:
    Every request of these steps goes to the shop.

    Given I use "shop" api

  @exports(login_id,login_A,login_M1,login_M2,login_sessionKey)
  @imports(customer_email,customer_password)
  Scenario: the customer sends a login proof
    The two requests of an SRP-6a login. The answer is checked by the next step.

    # Start
    # The shop returns the salt and its public value `b`.

    Given the request body is:
      """
      {"email": "<<customer_email>>"}
      """
    When I request "/api/v1/auth/srp/start" using HTTP POST
    Then the response code is 200
    And extract "login_id" from JSON as "login_id"
    And extract "salt" from JSON as "salt"
    And extract "b" from JSON as "b"

    # Proof
    # SRP-6a: the password stays with the client, only the proof is sent.

    Given I use "shop" srp
    And I start an SRP login as "login"
    And I complete SRP login "login" for "<<customer_email>>" with password "<<customer_password>>" salt "<<salt>>" and "<<b>>"
    And the request body is:
      """
      {"login_id": "<<login_id>>", "a": "<<login_A>>", "m1": "<<login_M1>>"}
      """
    When I request "/api/v1/auth/srp/finish" using HTTP POST

  @exports(login_id,login_A,login_M1,login_sessionKey,session_id)
  @imports(customer_email,customer_password)
  Scenario: the customer logs in
    A successful login.

    Given the customer sends a login proof
    Then the response code is 200
    # `m2` is the shop's proof that it holds the verifier of this password.
    And the response body contains JSON:
      """
      {"m2": "<<login_M2>>"}
      """
    And extract "session_id" from JSON as "session_id"

  @imports(customer_email)
  Scenario: the customer logs in with a wrong password
    A login attempt with a password that is not the customer's.

    Given set variable "customer_password" to "not the password"
    When the customer sends a login proof

  @imports(login_id,login_A,login_M1)
  Scenario: the customer sends the same login proof again
    Replays the last proof.

    Given the request body is:
      """
      {"login_id": "<<login_id>>", "a": "<<login_A>>", "m1": "<<login_M1>>"}
      """
    When I request "/api/v1/auth/srp/finish" using HTTP POST

  Scenario: the login is refused as invalid
    Checks the refusal of a bad or repeated proof.

    Then the response code is 401
    And the response body contains JSON:
      """
      {"error": {"code": "invalid_credentials"}}
      """

  Scenario: the login is refused because the address is not confirmed
    Checks the refusal before confirmation.

    Then the response code is 403
    And the response body contains JSON:
      """
      {"error": {"code": "email_not_confirmed"}}
      """
