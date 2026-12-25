Feature: Cart

  A guest fills a cart without an account and keeps it after login.

  Scenario: A guest adds, changes and removes items
    The cart is kept by the shop; the guest holds its token.

    When a guest puts 1 of "BK-035" into a new cart
    And the guest puts 1 of "CL-006-XS" into the cart
    And the guest puts 3 of "BK-035" into the cart
    And the guest removes "CL-006-XS" from the cart
    And the guest opens the cart
    Then the cart holds 3 of "BK-035"
    And the cart holds no "CL-006-XS"
    And the cart costs 15000 cents, delivery 0 cents, 15000 cents in all with 2603 cents VAT

  Scenario: Delivery is charged below 100.00 EUR
    One 50.00 EUR book.

    When a guest puts 1 of "BK-035" into a new cart
    And the guest opens the cart
    Then the cart costs 5000 cents, delivery 490 cents, 5490 cents in all with 953 cents VAT

  Scenario: Delivery is free at exactly 100.00 EUR
    Two 50.00 EUR books.

    When a guest puts 2 of "BK-035" into a new cart
    And the guest opens the cart
    Then the cart costs 10000 cents, delivery 0 cents, 10000 cents in all with 1736 cents VAT

  Scenario: Without a token the cart is empty
    Looking does not create a cart.

    When someone opens the cart without a token
    Then the cart is empty

  Scenario: The guest's cart becomes the customer's after login
    Nothing put in as a guest is lost.

    When a guest puts 2 of "BK-035" into a new cart
    And a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer takes over the guest's cart
    Then the cart takes over the items
    When the customer opens the cart
    Then the cart holds 2 of "BK-035"

  Scenario: The larger quantity wins
    An item in both carts is not added up.

    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer puts 3 of "BK-035" into the cart
    And the customer puts 1 of "CL-006-XS" into the cart
    When a guest puts 1 of "BK-035" into a new cart
    And the guest puts 2 of "CL-006-XS" into the cart
    And the customer takes over the guest's cart
    Then the cart takes over the items
    When the customer opens the cart
    Then the cart holds 3 of "BK-035"
    And the cart holds 2 of "CL-006-XS"

  Scenario: A merge over the limit keeps what fits
    A cart holds 50 different items. The guest's items come in SKU order until it is full.

    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer puts 1 of "BK-035" into the cart
    When a guest fills a new cart with 50 different items
    And the customer takes over the guest's cart
    Then the cart takes over the items
    And the merge dropped only "EL-050"
    When the customer opens the cart
    Then the cart holds 50 different items
    And the cart holds 1 of "BK-035"
    And the cart holds 1 of "EL-049"
    And the cart holds no "EL-050"
    When the guest opens the cart
    Then there is no such cart

  Scenario: A used token
    The guest's cart and its token are gone after the merge.

    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    When a guest puts 1 of "BK-035" into a new cart
    And the customer takes over the guest's cart
    Then the cart takes over the items
    When the guest opens the cart
    Then there is no such cart
    When the customer takes over the guest's cart
    Then there is no such cart

  Scenario: A bad signature does not fall back to the guest
    A request that claims to be a customer's is checked as one.

    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    When a guest puts 1 of "BK-035" into a new cart
    And someone signs a change of the guest's cart with another key
    Then the request is refused as unauthorized
    When the guest opens the cart
    Then the cart holds 1 of "BK-035"

  Scenario: An unknown product
    Only what the catalog sells goes into a cart.

    When a guest asks for 1 of "XX-000"
    Then the cart refuses an unknown product

  Scenario: A quantity of 11
    At most 10 of one item.

    When a guest asks for 11 of "BK-035"
    Then the cart refuses the quantity
