Feature: Catalog steps

  Background:
    Given I use "shop" api

  Scenario: I open the list of categories
    When I request "/api/v1/categories" using HTTP GET
    Then the response code is 200

  Scenario: the catalog has the categories Electronics, Books, Clothing and Home
    Then the response body equals JSON:
      """
      {"items": [
        {"slug": "books", "name": "Books"},
        {"slug": "clothing", "name": "Clothing"},
        {"slug": "electronics", "name": "Electronics"},
        {"slug": "home", "name": "Home"}
      ]}
      """

  Scenario: I browse the whole catalog
    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: I browse the category "{category:text}"
    Given the query parameter "category" is "<<category>>"
    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: I search the catalog for "{text:text}"
    Given the query parameter "q" is "<<text>>"
    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: I look for products priced from {from:uint} to {to:uint} cents
    Given the query parameter "price_min" is "<<from>>"
    And the query parameter "price_max" is "<<to>>"
    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: I look for books in the language "{language:text}"
    Given the query parameter "category" is "books"
    And the query parameter "attr.language" is "<<language>>"
    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: I look for clothing in size "{size:text}"
    Given the query parameter "category" is "clothing"
    And the query parameter "attr.size" is "<<size>>"
    And the query parameter "per_page" is "100"
    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: I look for clothing in size "{size:text}" and color "{color:text}"
    Given the query parameter "category" is "clothing"
    And the query parameter "attr.size" is "<<size>>"
    And the query parameter "attr.color" is "<<color>>"
    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: I sort the catalog by "{order:text}"
    Given the query parameter "sort" is "<<order>>"
    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: I open page {page:uint} of the category "{category:text}" with {size:uint} products per page
    Given the query parameter "category" is "<<category>>"
    And the query parameter "page" is "<<page>>"
    And the query parameter "per_page" is "<<size>>"
    When I request "/api/v1/products" using HTTP GET
    Then the response code is 200

  Scenario: {count:uint} products are found
    Then the response body contains JSON:
      """
      {"total": <<count>>}
      """

  Scenario: the page shows {count:uint} products
    Then the JSON node "items" should have <<count>> elements

  Scenario: the first product is "{name:text}"
    When extract "items[0].name" from JSON as "first"
    Then variable "first" should be equal to "<<name>>"

  Scenario: "{name:text}" is among the products
    Then the JSON node "items[name='<<name>>']" should exist

  Scenario: "{name:text}" is not among the products
    Then the JSON node "items[name='<<name>>']" should not exist

  Scenario: every product is in the category "{category:text}"
    Then the JSON node "items[category!='<<category>>']" should not exist

  Scenario: every product costs from {from:uint} to {to:uint} cents
    Then the JSON node "items[price_cents < <<from>>]" should not exist
    And the JSON node "items[price_cents > <<to>>]" should not exist

  Scenario: I open the product "{slug:text}"
    When I request "/api/v1/products/<<slug>>" using HTTP GET

  Scenario: I see "{name:text}" priced at {price:uint} cents
    Then the response code is 200
    And the response body contains JSON:
      """
      {"name": "<<name>>", "price_cents": <<price>>, "currency": "EUR"}
      """

  Scenario: it is offered in size "{size:text}" and color "{color:text}"
    Then the JSON node "variants[attributes.size='<<size>>'][attributes.color='<<color>>']" should exist

  Scenario: there is no such product
    Then the response code is 404
    And the response body contains JSON:
      """
      {"error": {"code": "not_found"}}
      """
