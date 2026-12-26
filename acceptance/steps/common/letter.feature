Feature: Letter steps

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
