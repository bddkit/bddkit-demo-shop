Feature: Forced colours
  A reader's own colours, as a contrast theme of Windows gives them, keep what
  the shop says by a fill or a border. axe-core does not look at this.

  Background:
    Given the shop is up
    And I use "contrast" browser

  Scenario: The chosen variant, the department and the main buttons keep their shape
    When I am on "/product/saffron-jacket"
    Then the page shows the heading "Saffron Jacket"
    And the chosen choice stands out in forced colours
    When I follow "Books"
    Then the page shows the heading "Books"
    And only the current department is underlined
    And each plate has a rule of its own in forced colours
    When I put the product "saffron-jacket" into the cart
    And I follow "Go to cart"
    Then the page shows the heading "Cart"
    And "main a.button" has a border in forced colours
    # The provider's page is another site with its own styles.
    Given a payment of 1000 cents that returns to "/cart"
    When I open the page of the payment
    Then the page says "Payment to"
    And "main button" has a border in forced colours
