Feature: Cart and checkout
  A guest's cart survives the login and becomes an order.

  Background:
    Given the shop is up

  Scenario Outline: A guest's cart after login, <browser>
    Given I use "<browser>" browser
    When I am on "/cart"
    Then the page says "Your cart is empty"
    And the page fits the window
    And the page has no accessibility violations
    And the browser console should have no errors
    When I put the product "zephyr-handbook" into the cart
    And I am on "/cart"
    Then the page says "Zephyr Handbook"
    And the page says "Add 50.00 EUR more for free delivery"
    And the page fits the window
    And the page has no accessibility violations
    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the address is confirmed
    When I am on "/cart"
    And I follow "Check out"
    Then the page says "New here?"
    And the page says "Log in to check out. Your cart is kept."
    When the customer fills in the login form
    # Not by the heading first: the form that leaves has one too, and it goes stale while it is read.
    Then the page says "Delivery address"
    And the page shows the heading "Checkout"
    And I should be on "/checkout"
    And the page says "54.90 EUR"
    And the "main .summary" element should contain "1 × Zephyr Handbook"
    And the "main" element should contain "Edit cart"
    And the page fits the window
    And the page has no accessibility violations
    When I am on "/cart"
    Then the page says "Zephyr Handbook"
    And the "header" element should contain "Cart (1)"
    And the browser console should have no errors

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |

  Scenario Outline: Delivery is free at exactly 100.00 EUR, <browser>
    Given I use "<browser>" browser
    And I put the product "zephyr-handbook" into the cart
    When I am on "/cart"
    Then the page says "Add 50.00 EUR more for free delivery"
    When I select "2" from "Quantity of Zephyr Handbook"
    Then the page says "Delivery is free"
    And the shop announces "Quantity of Zephyr Handbook is now 2."
    And the quantity has its label on a phone
    And the page says "100.00 EUR"
    And the "header" element should contain "Cart (2)"
    And the page fits the window
    And the page has no accessibility violations
    When I select "1" from "Quantity of Zephyr Handbook"
    Then the page says "Add 50.00 EUR more for free delivery"
    When a cart line gets a name with no place to break
    Then the page fits the window
    When I press "Remove Zephyr Handbook"
    Then the page says "Your cart is empty"
    And the shop announces "Zephyr Handbook was removed from your cart."
    And the "header" element should not contain "Cart ("
    And the browser console should have no errors

    Examples:
      | browser       |
      | desktop-light |
      | phone-dark    |

  Scenario Outline: A sold-out line is marked and can be removed, <browser>
    Given I use "<browser>" browser
    # A variant of this scenario's own: its stock is taken away below.
    And set variable "sku" to "T54-<<unique()>>"
    And I have "product_variants" with "sku: <<sku>>, product: juniper-handbook, attributes: {}, stock: 5"
    And a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer sees the profile
    And the customer number is noted
    And I put the product "juniper-handbook?sku=<<sku>>" into the cart
    And I put the product "zephyr-handbook" into the cart
    When I am on "/checkout"
    Then the page shows the heading "Checkout"
    When the customer fills in the delivery address
    And I update "product_variants" with "stock: 0" where "sku: <<sku>>"
    And I press "Place order and pay"
    Then the page says "There is not enough in stock"
    And the "xpath=//tr[contains(.,'Not enough in stock')]" element should contain "Juniper Handbook"
    And the "Full name" field should contain "Ada Lovelace"
    And the page fits the window
    And the page has no accessibility violations
    When I press "Remove Juniper Handbook"
    Then I expect the next assertion to pass within "10" seconds
    And the "main" element should not contain "Juniper Handbook"
    And the "main" element should not contain "There is not enough in stock"
    When I press "Place order and pay"
    Then the browser has left for the payment page
    When I delete "product_variants" where "sku: <<sku>>"

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |

  Scenario Outline: A changed price is shown before the order, <browser>
    Given I use "<browser>" browser
    # No other scenario touches this product. The first step also repairs a run
    # that stopped before the price was put back.
    And I update "products" with "price_cents: 3900" where "slug: russet-kettle"
    And a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer sees the profile
    And the customer number is noted
    And I put the product "russet-kettle" into the cart
    When I am on "/checkout"
    Then the page says "43.90 EUR"
    When the customer fills in the delivery address
    And I update "products" with "price_cents: 4500" where "slug: russet-kettle"
    And I press "Place order and pay"
    Then the page says "The total was 43.90 EUR and is now 49.90 EUR"
    And I should be on "/checkout"
    And the page fits the window
    And the page has no accessibility violations
    When I press "Place order and pay"
    Then the browser has left for the payment page
    When I update "products" with "price_cents: 3900" where "slug: russet-kettle"

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |

  Scenario Outline: A double click places one order, <browser>
    Given I use "<browser>" browser
    # A variant of this scenario's own: its stock counts the orders.
    And set variable "sku" to "T54-<<unique()>>"
    And I have "product_variants" with "sku: <<sku>>, product: juniper-handbook, attributes: {}, stock: 5"
    And a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer sees the profile
    And the customer number is noted
    And I put the product "juniper-handbook?sku=<<sku>>" into the cart
    And I am on "/checkout"
    Then the page shows the heading "Checkout"
    When the customer fills in the delivery address
    # One script: a second press of the driver fails once the page has moved on.
    And I execute the script "const button = [...document.querySelectorAll('main button')].find((b) => b.textContent === 'Place order and pay'); button.click(); button.click()"
    Then the browser has left for the payment page
    And I should have "product_variants" with "sku: <<sku>>, stock: 4"
    When I delete "product_variants" where "sku: <<sku>>"

    Examples:
      | browser       |
      | desktop-light |
      | phone-dark    |

  Scenario Outline: Items that did not fit are named after login, <browser>
    A cart holds 50 different items. The guest's come in SKU order until it is full.

    Given I use "<browser>" browser
    And a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer sees the profile
    And I put the product "zephyr-handbook" into the cart
    And I am on "/account"
    When I press "Log out"
    Then the page says "You are logged out"
    Given a guest fills a new cart with 50 different items
    And the browser holds the guest token "<<cart_secret>>"
    When I am on "/login?next=%2Fcart"
    And the customer fills in the login form
    Then the page says "Your cart was full"
    And the page says "These did not fit: Velvet Laptop"
    And the "header" element should contain "Cart (50)"
    And the "main .top" element should contain "Check out"
    And the page fits the window
    And the page has no accessibility violations
    When I remove a line from the middle of the cart
    Then the shop announces "was removed from your cart."
    And the page stayed where it was, with the focus on the next line

    Examples:
      | browser       |
      | desktop-light |
      | phone-dark    |

  Scenario: A token the shop does not know starts a new cart
    Given I am on "/"
    And the page says "Departments"
    And the browser holds the guest token "00000000000000000000000000000000"
    When I put the product "zephyr-handbook" into the cart
    Then the "header" element should contain "Cart (1)"
