Feature: The provider's payment page
  The customer pays on another company's site and comes back.

  Background:
    Given the shop is up

  Scenario Outline: A declined card, then a good one, <browser>
    Given I use "<browser>" browser
    And a payment of 1000 cents that returns to "/cart"
    When I open the page of the payment
    Then the page title should be "Tollgate Pay"
    And the page says "10.00 EUR"
    And the page says "Order reference"
    And the page says "Payment to bddkit demo shop"
    And the page says "4242 4242 4242 4242"
    And the page says "4000 0000 0000 0002"
    And the page says "Back to the shop"
    And the page fits the window
    And the page has no accessibility violations
    And the browser console should have no errors
    # Lost by a load, so it shows that the page was never left.
    When I execute the script "window.stayed = 'yes'"
    And I fill in "Card number" with "4000 0000 0000 0002"
    # One script: the waiting state lasts only as long as the card is processed.
    And I execute the script "const button = document.querySelector('button'); button.click(); return button.textContent + ' ' + button.disabled"
    Then variable "script_result" should be equal to "Checking the card true"
    And the page says "The card was declined"
    And the "Card number" field should contain "4000 0000 0000 0002"
    And the page fits the window
    And the page has no accessibility violations
    When I execute the script "return window.stayed"
    Then variable "script_result" should be equal to "yes"
    When I fill in "Card number" with "4242 4242 4242 4242"
    And I press "Pay 10.00 EUR"
    # A failed poll takes a screenshot, which hangs for 10 seconds while the browser changes sites.
    Then I expect the next assertion to pass within "30" seconds
    And I should be on "https://local-demo-shop.bddkit.dev/cart"
    When I open the page of the payment
    Then the page says "Already paid"
    And the page says "Back to the shop"
    And the page fits the window
    And the page has no accessibility violations
    And the browser console should have no errors

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |

  Scenario Outline: A good card brings the customer back to the order, <browser>
    Given I use "<browser>" browser
    And a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer sees the profile
    And the customer number is noted
    And I put the product "zephyr-handbook" into the cart
    When I am on "/checkout"
    Then the page shows the heading "Checkout"
    When the customer fills in the delivery address
    And I press "Place order and pay"
    Then the browser has left for the payment page
    And the page says "54.90 EUR"
    When I fill in "Card number" with "4242424242424242"
    And I press "Pay 54.90 EUR"
    Then I expect the next assertion to pass within "10" seconds
    And I should have "orders" with "customer_id: <<customer_id>>, status: paid"
    When I extract "id" from "orders" with "customer_id: <<customer_id>>" as "order_id"
    # A failed poll takes a screenshot, which hangs for 10 seconds while the browser changes sites.
    Then I expect the next assertion to pass within "30" seconds
    And I should be on "https://local-demo-shop.bddkit.dev/orders/<<order_id>>"

    Examples:
      | browser       |
      | desktop-light |
      | phone-dark    |

  Scenario Outline: A cancelled payment takes no card, <browser>
    Given I use "<browser>" browser
    And a payment of 2500 cents that returns to "/cart"
    And the shop closes the payment
    When I open the page of the payment
    Then the page says "Payment cancelled"
    And the page says "Back to the shop"
    And the "main" element should not contain "Card number"
    And the page fits the window
    And the page has no accessibility violations
    And the browser console should have no errors

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |

  Scenario Outline: The page says why a card was not taken, <browser>
    Given I use "<browser>" browser
    And a payment of 1000 cents that returns to "/cart"
    And I open the page of the payment
    When I fill in "Card number" with "1111"
    And I press "Pay 10.00 EUR"
    Then the page says "This card is not one of the test cards"
    And the "Card number" field should contain "1111"
    # The order is cancelled in another tab while the page is open.
    When the shop closes the payment
    And I fill in "Card number" with "4242424242424242"
    And I press "Pay 10.00 EUR"
    # The page loads again. Only the new one has this heading, so no old element is read.
    Then I expect the next assertion to pass within "30" seconds
    And the "main h2" element should contain "Payment cancelled"

    Examples:
      | browser       |
      | desktop-light |
      | phone-dark    |

  Scenario Outline: An unknown payment has no way but the shop itself, <browser>
    Given I use "<browser>" browser
    When I am on "https://local-demo-pay.bddkit.dev/pay/00000000-0000-0000-0000-000000000000"
    Then the page says "Payment not found"
    And the page says "Return to the shop"
    When I execute the script "return String(document.querySelectorAll('a, input, button').length)"
    Then variable "script_result" should be equal to "0"
    And the page fits the window
    And the page has no accessibility violations

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |
