Feature: Catalog

  A guest browses the catalog without an account.

  Scenario: The categories
    The shop sells four categories.

    When I open the list of categories
    Then the catalog has the categories Electronics, Books, Clothing and Home

  Scenario: The whole catalog comes a page at a time
    Without filters the shop returns the first page of all products.

    When I browse the whole catalog
    Then 200 products are found
    And the page shows 20 products
    And the first product is "Amber Chronicle"

  Scenario: By category
    A category narrows both the total and the page.

    When I browse the category "books"
    Then 50 products are found
    And the page shows 20 products
    And every product is in the category "books"

  Scenario: By name, in any letter case
    The search matches a part of the name and ignores letter case.

    When I search the catalog for "LAMP"
    Then 11 products are found
    And "Amber Lamp" is among the products
    And "Amber Laptop" is not among the products

  Scenario: By price range
    Both ends of the range are included. Prices are in cents.

    When I look for products priced from 44900 to 46900 cents
    Then 3 products are found
    And every product costs from 44900 to 46900 cents
    And "Velvet Monitor" is among the products

  Scenario: Books by language
    Attributes depend on the category: a book has a language.

    When I look for books in the language "Latvian"
    Then 12 products are found
    And "Garnet Atlas" is among the products
    And "Amber Chronicle" is not among the products

  Scenario: Clothing by size
    A garment is found when any of its variants has the size.

    When I look for clothing in size "XS"
    Then 21 products are found
    And "Amber Shirt" is among the products
    And "Amber Parka" is not among the products

  Scenario: Size and color belong to the same variant
    A red variant in another size does not make a match.

    When I look for clothing in size "XS" and color "red"
    Then 4 products are found
    And "Velvet Jacket" is among the products
    And "Velvet Shirt" is not among the products

  Scenario: Cheapest first
    Ascending order by price.

    When I sort the catalog by "price"
    Then the first product is "Harbor Stories"

  Scenario: Most expensive first
    A minus sign reverses the order.

    When I sort the catalog by "-price"
    Then the first product is "Velvet Laptop"

  Scenario: By name
    Alphabetical order.

    When I sort the catalog by "name"
    Then the first product is "Amber Chronicle"

  Scenario: Paging
    The total counts every match, the page only its own products.

    When I open page 2 of the category "books" with 10 products per page
    Then 50 products are found
    And the page shows 10 products
    And the first product is "Garnet Stories"

  Scenario: A page past the end is empty
    Asking past the last page is not an error.

    When I open page 6 of the category "books" with 10 products per page
    Then 50 products are found
    And the page shows 0 products

  Scenario: A product with its variants
    A product page lists the sizes and colors on offer.

    When I open the product "amber-shirt"
    Then I see "Amber Shirt" priced at 3990 cents
    And it is offered in size "XS" and color "blue"

  Scenario: An unknown product
    A wrong address gives a clear refusal.

    When I open the product "no-such-thing"
    Then there is no such product

  Scenario: Too many filters
    A request may filter on at most ten attributes.

    When I filter the catalog by eleven attributes
    Then the filters are refused

  Scenario: The categories list their filters
    A page builds its filters from these: language for books, size, colour and material for clothing.

    When I open the list of categories
    Then "books" can be filtered by "language" with the value "Latvian"
    And "clothing" can be filtered by "size" with the value "XS"
    And "clothing" can be filtered by "color" with the value "red"
    And "clothing" can be filtered by "material" with the value "wool"
    And "books" has no filter "pages"
    And "home" has no filter "dimensions"

  Scenario: A sold-out product is marked in the list
    The list says what cannot be bought before the product is opened.

    When I search the catalog for "Projector"
    Then "Zephyr Projector" is marked as sold out
    And "Umber Projector" is marked as in stock
    When I search the catalog for "Saffron Jacket"
    Then "Saffron Jacket" is marked as in stock

  Scenario: By SKU
    An exact SKU finds its product.

    When I search the catalog for "EL-003"
    Then 1 products are found
    And "Zephyr Projector" is among the products
    When I search the category "home" for "EL-003"
    Then 0 products are found

  Scenario: A list names the variants of each product
    A page draws each product in a colour it is sold in, and shows its item number.

    When I search the catalog for "Amber Shirt"
    Then "Amber Shirt" is listed with a variant of color "blue"
