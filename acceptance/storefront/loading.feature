Feature: Loading
  A page that stays still while it loads, and files that are sent small and kept.

  Background:
    Given the shop is up

  Scenario Outline: A phone page does not jump, <page>
    The account link arrives after the page: its place is held from the start.

    Given I use "phone-light" browser
    When I am on "<page>"
    Then the header says "Log in"
    And the page says "<text>"
    And the page has not jumped while it loaded

    Examples:
      | page                   | text     |
      | /product/velvet-laptop | SKU      |
      | /category/books        | products |

  Scenario: Files are compressed and cached, and the tab has an icon
    Given I use "desktop-light" browser
    When I am on "/"
    Then the shop's files are compressed and its assets are kept, and the API is neither
    And the tab has an icon
    And the browser console should have no errors
