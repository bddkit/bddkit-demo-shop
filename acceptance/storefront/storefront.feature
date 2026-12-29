Feature: The storefront
  Every page at desktop and phone width, in the light and the dark theme.

  Background:
    Given the shop is up

  Scenario Outline: The <browser> browser has its width and theme
    Given I use "<browser>" browser
    And I am on "/"
    When I look at the window
    Then variable "window" should be equal to "<window>"

    Examples:
      | browser       | window        |
      | desktop-light | desktop light |
      | desktop-dark  | desktop dark  |
      | phone-light   | 390 light     |
      | phone-dark    | 390 dark      |

  Scenario Outline: The home page opens and has a title, <browser>
    Given I use "<browser>" browser
    When I am on "/"
    Then the page title should be "bddkit demo shop"
    And the page shows the heading "bddkit demo shop"
    And the page fits the window
    And the page has no accessibility violations
    And the browser console should have no errors

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |

  Scenario: A page keeps its title when the header has drawn itself
    The session and the cart arrive after the page, and the header is drawn again.

    Given I use "desktop-light" browser
    When I am on "/register"
    Then the header says "Log in"
    And the page title should be "Create an account - bddkit demo shop"
    When I am on "/confirm"
    Then the header says "Log in"
    And the page title should be "Check your letters - bddkit demo shop"
    When I put the product "zephyr-handbook" into the cart
    Then the header says "Cart (1)"
    And the page title should be "Zephyr Handbook - bddkit demo shop"
    When I reload the page
    Then the header says "Cart (1)"
    And the page says "SKU"
    And the page title should be "Zephyr Handbook - bddkit demo shop"

  Scenario Outline: A deep link survives a reload, <browser>
    Given I use "<browser>" browser
    And I am on "/"
    And the page shows the heading "bddkit demo shop"
    When I follow "Cart"
    Then the page shows the heading "Cart"
    And I should be on "/cart"
    And the page title should be "Cart - bddkit demo shop"
    When I reload the page
    Then the page shows the heading "Cart"
    And I should be on "/cart"
    And the page fits the window
    And the page has no accessibility violations
    And the browser console should have no errors

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |

  Scenario Outline: An unknown address shows a page that says so, <browser>
    Given I use "<browser>" browser
    When I am on "/no-such-page"
    Then the page shows the heading "Page not found"
    And the page title should be "Page not found - bddkit demo shop"
    And the page fits the window
    And the page has no accessibility violations
    When I follow "bddkit demo shop"
    Then the page shows the heading "bddkit demo shop"
    And I should be on "/"

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |
