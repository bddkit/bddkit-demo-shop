Feature: Health steps

  Scenario: the shop is up
    When I request "/healthz" using HTTP GET
    Then the response code is 200
