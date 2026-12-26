Feature: Catalog steps

  Background:
    Every request of these steps goes to the shop.

    Given I use "shop" api

  Scenario: I open the list of categories
    Asks for the categories.

    When I request "/api/v1/categories" using HTTP GET
    Then the response code is 200

  Scenario: the catalog has the categories Electronics, Books, Clothing and Home
    Checks that there are exactly these four categories.

    Then the response body equals JSON:
      """
      {"items": [
        {"slug": "books", "name": "Books", "filters": [
          {"name": "author", "values": ["Ada Verrill", "Bram Ostwick", "Celia Marrow", "Dario Penhale", "Elin Sorvik", "Femi Adelbrook", "Greta Lindqvist", "Hugo Varela", "Ines Carrow", "Jonas Pell"]},
          {"name": "language", "values": ["English", "French", "German", "Latvian"]}
        ]},
        {"slug": "clothing", "name": "Clothing", "filters": [
          {"name": "brand", "values": ["Brindlow", "Korvane", "Mirelle", "Osterly", "Plimsen", "Quellby", "Tessaro", "Varnholt"]},
          {"name": "material", "values": ["cotton", "fleece", "linen", "wool"]},
          {"name": "color", "values": ["black", "blue", "green", "grey", "red"]},
          {"name": "size", "values": ["XS", "S", "M", "L", "XL"]}
        ]},
        {"slug": "electronics", "name": "Electronics", "filters": [
          {"name": "brand", "values": ["Brindlow", "Korvane", "Mirelle", "Osterly", "Plimsen", "Quellby", "Tessaro", "Varnholt"]},
          {"name": "screen_size", "values": [11, 14, 24, 27, 32, 55]},
          {"name": "warranty", "values": ["1 year", "2 years", "3 years"]}
        ]},
        {"slug": "home", "name": "Home", "filters": [
          {"name": "material", "values": ["ceramic", "glass", "oak", "steel", "wool"]}
        ]}
      ]}
      """

  Scenario: I browse the whole catalog
    Asks for the first page of all products.

    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: I browse the category "{category:text}"
    Asks for the products of one category.

    Given the query parameter "category" is "<<category>>"
    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: I search the catalog for "{text:text}"
    Searches the products by name.

    Given the query parameter "q" is "<<text>>"
    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: I look for products priced from {from:uint} to {to:uint} cents
    Filters the products by price.

    Given the query parameter "price_min" is "<<from>>"
    And the query parameter "price_max" is "<<to>>"
    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: I look for books in the language "{language:text}"
    Filters the books by language.

    Given the query parameter "category" is "books"
    And the query parameter "attr.language" is "<<language>>"
    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: I look for clothing in size "{size:text}"
    Filters the clothing by size.

    Given the query parameter "category" is "clothing"
    And the query parameter "attr.size" is "<<size>>"
    # The largest page, so that the named products are in the answer.
    And the query parameter "per_page" is "100"
    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: I look for clothing in size "{size:text}" and color "{color:text}"
    Filters the clothing by size and color.

    Given the query parameter "category" is "clothing"
    And the query parameter "attr.size" is "<<size>>"
    And the query parameter "attr.color" is "<<color>>"
    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: I sort the catalog by "{order:text}"
    Asks for the products in the given order.

    Given the query parameter "sort" is "<<order>>"
    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: I open page {page:uint} of the category "{category:text}" with {size:uint} products per page
    Asks for one page of a category.

    Given the query parameter "category" is "<<category>>"
    And the query parameter "page" is "<<page>>"
    And the query parameter "per_page" is "<<size>>"
    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: {count:uint} products are found
    Checks the total number of matches.

    Then the response body contains JSON:
      """
      {"total": <<count>>}
      """

  Scenario: the page shows {count:uint} products
    Checks the number of products on the page.

    Then the JSON node "items" should have <<count>> elements

  Scenario: the first product is "{name:text}"
    Checks which product leads the list.

    When extract "items[0].name" from JSON as "first"
    Then variable "first" should be equal to "<<name>>"

  Scenario: "{name:text}" is among the products
    Checks that the page has the product.

    Then the JSON node "items[name='<<name>>']" should exist

  Scenario: "{name:text}" is not among the products
    Checks that the page lacks the product.

    Then the JSON node "items[name='<<name>>']" should not exist

  Scenario: every product is in the category "{category:text}"
    Checks that no other category got into the page.

    Then the JSON node "items[category!='<<category>>']" should not exist

  Scenario: every product costs from {from:uint} to {to:uint} cents
    Checks that no price on the page is outside the range.

    Then the JSON node "items[price_cents < <<from>>]" should not exist
    And the JSON node "items[price_cents > <<to>>]" should not exist

  Scenario: I open the product "{slug:text}"
    Opens a product by its address. The answer is checked by the next step.

    When I request "/api/v1/products/<<slug>>" using HTTP GET

  Scenario: I see "{name:text}" priced at {price:uint} cents
    Checks the name and the price of the opened product.

    Then the response code is 200
    And the response body contains JSON:
      """
      {"name": "<<name>>", "price_cents": <<price>>, "currency": "EUR"}
      """

  Scenario: it is offered in size "{size:text}" and color "{color:text}"
    Checks that the product has this variant.

    Then the JSON node "variants[attributes.size='<<size>>'][attributes.color='<<color>>']" should exist

  Scenario: there is no such product
    Checks the refusal for an unknown product.

    Then the response code is 404
    And the response body contains JSON:
      """
      {"error": {"code": "not_found"}}
      """

  Scenario: I filter the catalog by eleven attributes
    Sends one attribute filter more than the shop takes. The answer is checked by the next step.

    When I request "/api/v1/products?attr.a1=x&attr.a2=x&attr.a3=x&attr.a4=x&attr.a5=x&attr.a6=x&attr.a7=x&attr.a8=x&attr.a9=x&attr.a10=x&attr.a11=x" using HTTP GET

  Scenario: the filters are refused
    Checks the refusal of a filter.

    Then the response code is 422
    And the response body contains JSON:
      """
      {"error": {"code": "invalid_filter"}}
      """

  Scenario: "{category:text}" can be filtered by "{filter:text}" with the value "{value:text}"
    Checks that the list of categories offers this filter value.

    Then the response body contains JSON:
      """
      {"items": [{"slug": "<<category>>", "filters": [{"name": "<<filter>>", "values": ["<<value>>"]}]}]}
      """

  Scenario: "{category:text}" has no filter "{filter:text}"
    Checks that the list of categories does not offer this attribute.

    Then the JSON node "items[slug='<<category>>'].filters[name='<<filter>>']" should not exist

  Scenario: "{name:text}" is marked as sold out
    Checks that the list says the product cannot be bought.

    Then the response body contains JSON:
      """
      {"items": [{"name": "<<name>>", "in_stock": false}]}
      """

  Scenario: "{name:text}" is marked as in stock
    Checks that the list says the product can be bought.

    Then the response body contains JSON:
      """
      {"items": [{"name": "<<name>>", "in_stock": true}]}
      """

  Scenario: I search the category "{category:text}" for "{text:text}"
    Searches the products of one category.

    Given the query parameter "category" is "<<category>>"
    And the query parameter "q" is "<<text>>"
    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: "{name:text}" is listed with a variant of color "{color:text}"
    Checks that the list sends the variant.

    Then the JSON node "items[name='<<name>>'].variants[attributes.color='<<color>>']" should exist
