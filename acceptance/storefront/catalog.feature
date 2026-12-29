Feature: Catalog and product pages
  A guest finds a product and chooses its variant.

  Background:
    Given the shop is up

  Scenario Outline: Home leads to a department, <browser>
    Given I use "<browser>" browser
    When I am on "/"
    Then the page says "From the clothing shelf"
    And the page says "Departments"
    And the page fits the window
    And the page has no accessibility violations
    And the browser console should have no errors
    When I follow "Books"
    Then the page shows the heading "Books"
    And the page says "50 products"
    And the focus is on the heading
    And the first link skips to the content

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |

  Scenario Outline: Clothing narrowed by size and colour, and Back returns to it, <browser>
    Given I use "<browser>" browser
    And I am on "/category/clothing"
    And the page says "50 products"
    When I open the filters
    And I select "XS" from "Size"
    And I select "red" from "Colour"
    And I press "Show results"
    Then the page says "4 products"
    And the address ends with "?attr.color=red&attr.size=XS"
    And the filters are put away, and say that 2 are chosen
    And the page fits the window
    And the page has no accessibility violations
    When I follow "Velvet Jacket"
    Then the page shows the heading "Velvet Jacket"
    And the choice "XS red" is chosen
    When I go back
    Then the page says "4 products"
    And the address ends with "?attr.color=red&attr.size=XS"
    And the "Size" field should contain "XS"
    When I follow "Clear the filters"
    Then the page says "50 products"
    And the address ends with ""
    And the browser console should have no errors

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |

  Scenario Outline: Back returns to the place in the list, <browser>
    Given I use "<browser>" browser
    And I am on "/category/books"
    And the page says "Harbor Stories"
    When I scroll to 600 and follow "Harbor Stories"
    Then the page shows the heading "Harbor Stories"
    And the focus is on the heading
    When I go back
    Then the page says "50 products"
    And the window is scrolled to 600

    Examples:
      | browser       |
      | desktop-light |
      | phone-dark    |

  Scenario Outline: A shared link opens the same filters, <browser>
    Given I use "<browser>" browser
    When I am on "/category/clothing?attr.color=red&attr.size=XS&utm_source=letter"
    Then the page says "4 products"
    And the "Size" field should contain "XS"
    And the "Colour" field should contain "red"
    And the page fits the window

    Examples:
      | browser       |
      | desktop-light |
      | phone-dark    |

  Scenario Outline: A sold-out size cannot be chosen, <browser>
    Given I use "<browser>" browser
    When I am on "/product/saffron-jacket"
    Then the page shows the heading "Saffron Jacket"
    And the choice "L" is sold out and cannot be chosen
    And the page says "SKU"
    And the page fits the window
    And the page has no accessibility violations
    When I choose "XL"
    Then the choice "XL black" is chosen
    And the page says "We have no XL in blue. The colour is now black."
    And the page says "CL-012-XL"
    And the browser console should have no errors

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |

  Scenario Outline: A price range, sorting and pages, <browser>
    Given I use "<browser>" browser
    And I am on "/category/books"
    And the page says "50 products"
    When I open the filters
    And I fill in "Price to, EUR" with "30"
    And I press "Show results"
    Then the address ends with "?price_max=3000"
    When I follow "Price, high first"
    Then the address ends with "?price_max=3000&sort=-price"
    And the page says "Next page"
    When I follow "Next page"
    Then the page says "Page 2 of"
    And the address ends with "?page=2&price_max=3000&sort=-price"
    And the focus is on the heading
    And the "Price to, EUR" field should contain "30"

    Examples:
      | browser       |
      | desktop-light |
      | phone-dark    |

  Scenario Outline: A sold-out product is found by its SKU, <browser>
    Given I use "<browser>" browser
    And I am on "/"
    When I fill in "Search by name or SKU" with "EL-003"
    And I press "Search"
    Then the page says "1 product"
    And the page says "Sold out"
    When I follow "Zephyr Projector"
    Then the page shows the heading "Zephyr Projector"
    And the page says "EL-003"
    And the page says "Sold out"
    And the page fits the window
    And the page has no accessibility violations
    # A load of the address fills the search box.
    When I am on "/search?q=EL-003"
    Then the page says "1 product"
    And the "Search by name or SKU" field should contain "EL-003"

    Examples:
      | browser       |
      | desktop-light |
      | phone-dark    |

  Scenario Outline: Nothing found has a way out, <browser>
    Given I use "<browser>" browser
    When I am on "/category/clothing?price_max=1"
    Then the page says "Nothing found"
    And the page fits the window
    And the page has no accessibility violations
    When I follow "Clear the filters"
    Then the page says "50 products"
    And the browser console should have no errors

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |

  Scenario Outline: An unknown product is said to be unknown, <browser>
    Given I use "<browser>" browser
    When I am on "/product/no-such-thing"
    Then the page shows the heading "No such product"
    And the page fits the window
    And the page has no accessibility violations
    When I follow "Go to the home page"
    Then the page says "From the clothing shelf"

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |

  Scenario Outline: A guest puts a garment into the cart, <browser>
    Given I use "<browser>" browser
    And I am on "/product/saffron-jacket"
    And the page shows the heading "Saffron Jacket"
    When I press "Add to cart"
    Then the page says "In your cart"
    And the "header" element should contain "Cart (1)"
    And the focus is still on "Add to cart"
    And the page fits the window
    And the page has no accessibility violations
    When I follow "Go to cart"
    Then the page shows the heading "Cart"

    Examples:
      | browser       |
      | desktop-light |
      | phone-dark    |

  Scenario: Text twice as large does not scroll a phone sideways
    Given I use "phone-light" browser
    And I am on "/search?sort=-price"
    And the page says "products"
    When the text is twice as large
    Then the page fits the window
    When I am on "/category/electronics?sort=-price"
    And the page says "products"
    And the text is twice as large
    Then the page fits the window
    # The longest prices of the shop: one of the dearest, and ten of it.
    When I am on "/product/velvet-laptop"
    And the page shows the heading "Velvet Laptop"
    And the text is twice as large
    Then the page fits the window
    When I press "Add to cart"
    Then the page says "In your cart"
    When I follow "Go to cart"
    Then the page shows the heading "Cart"
    When I select "10" from "main select"
    Then the header says "Cart (10)"
    And the page says "18,990.00 EUR"
    And the page fits the window
