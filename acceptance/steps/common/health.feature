Feature: Health steps

  Scenario: the shop is up
    Checks the health of the shop.

    When I request "/healthz" using HTTP GET
    Then the response code is 200
