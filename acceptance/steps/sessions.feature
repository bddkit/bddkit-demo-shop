Feature: Session steps

  Background:
    Every request of these steps goes to the shop.

    Given I use "shop" api

  @imports(session_id,login_sessionKey)
  Scenario: the customer asks for the profile
    Asks for the profile with a signed request.

    # Hawk: the id is the session, the key is the SRP session key.
    Given I sign the next request with Hawk id "<<session_id>>" and key "<<login_sessionKey>>"
    When I request "/api/v1/me" using HTTP GET

  @imports(customer_id,customer_email,session_id,login_sessionKey)
  Scenario: the customer sees the profile
    Checks that the profile holds the data given at registration.

    Given the customer asks for the profile
    Then the response code is 200
    And the response body contains JSON:
      """
      {
        "id": "<<customer_id>>",
        "email": "<<customer_email>>",
        "name": "Ada Lovelace",
        "phone": "+371 20000000"
      }
      """

  Scenario: someone asks for the profile without a signature
    Asks for the profile as a stranger.

    When I request "/api/v1/me" using HTTP GET

  @imports(session_id)
  Scenario: someone asks for the profile with another key
    Signs a request for the customer's session with a foreign key.

    Given set variable "login_sessionKey" to "0000000000000000000000000000000000000000000000000000000000000000"
    When the customer asks for the profile

  @imports(session_id,login_sessionKey)
  Scenario: the customer logs out
    Ends the session.

    Given I sign the next request with Hawk id "<<session_id>>" and key "<<login_sessionKey>>"
    When I request "/api/v1/sessions/current" using HTTP DELETE
    Then the response code is 204

  Scenario: the request is refused as unauthorized
    Checks that the shop does not let the request in.

    Then the response code is 401
    And the response body contains JSON:
      """
      {"error": {"code": "unauthorized"}}
      """
