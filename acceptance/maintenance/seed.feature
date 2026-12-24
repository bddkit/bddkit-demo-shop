@serial(maintenance)
Feature: The seed loaded again

  `shop migrate --seed` runs at every start of the stand. It brings the catalog up to date and leaves the stock of a variant that is already there.

  Scenario: Sold stock is not put back
    The stock of one variant, one that nobody orders, is changed in the database, then the seed is loaded again.

    When I extract "stock" from "product_variants" with "sku: BK-034" as "seeded_stock"
    And I update "product_variants" with "stock: 1234" where "sku: BK-034"
    And I run the command "docker compose exec -T shop shop migrate --seed"
    Then the command exit code is 0
    And the command output matches "200 products seeded"
    And I should have "product_variants" with "sku: BK-034, stock: 1234"
    # Back to what it was, for the next run.
    And I update "product_variants" with "stock: <<seeded_stock>>" where "sku: BK-034"

  Scenario: A cart survives the seed load
    The seed changes the catalog and leaves the carts.

    When a guest puts 2 of "BK-035" into a new cart
    And I run the command "docker compose exec -T shop shop migrate --seed"
    Then the command exit code is 0
    When the guest opens the cart
    Then the cart holds 2 of "BK-035"
