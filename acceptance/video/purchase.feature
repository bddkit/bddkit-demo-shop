# The purchase of ../shop/purchase.feature, told to a viewer: the same clicks,
# with notes on the page and time to read them. `I sleep` is here only for that.
# A loaded page drops the note and a change inside the shop's own pages does not,
# so each note is read before the page is left, or hidden.
Feature: Purchase, for the video

  Scenario: From a guest's cart to a paid order with its letter
    Given I am on "/search?q=BK-035"
    And the page says "No. BK-035"
    When I show a note:
      """
      A bddkit scenario buys a book by clicks. It starts as a guest.
      """
    And I sleep 4 seconds
    And I hide the note
    And I click on ".grid a"
    Then the page says "Add to cart"
    When I sleep 2 seconds
    And I press "Add to cart"
    Then the page says "In your cart"
    Given set variable "guest_sku" to "BK-035"
    And set variable "guest_quantity" to "1"
    When I sleep 2 seconds

    Given set variable "customer_email" to "ada-<<unique()>>@example.com"
    And set variable "customer_password" to "<<unique()>>-Lovelace"
    And I am on "/register"
    When I fill in "Email" with "<<customer_email>>"
    And I fill in "Name" with "Ada Lovelace"
    And I fill in "Phone" with "+371 20000000"
    And I fill in "Password" with "<<customer_password>>"
    And I show a note:
      """
      The password stays in the browser: the shop gets an SRP verifier. Vault encrypts the personal data.
      """
    And I sleep 6 seconds
    And I hide the note
    And I press "Create account"
    Then the page says "Check your letters"
    When I show a note:
      """
      Out of sight: the shop sent a letter with a code. bddkit reads it from the mail server.
      """
    Given the customer reads the code from the letter
    When I sleep 5 seconds
    And I fill in "Code from the letter" with "<<code>>"
    And I sleep 2 seconds
    And I hide the note
    And I press "Confirm address"
    Then the page says "Your address is confirmed"

    When I fill in "Password" with "<<customer_password>>"
    And I sleep 2 seconds
    And I press "Log in"
    Then the page says "Customer number"
    When I sleep 2 seconds

    Given the customer takes over the guest's cart
    Then the cart takes over the items
    When I show a note:
      """
      The guest's cart is now the customer's.
      """
    And I sleep 4 seconds

    Given I am on "/checkout"
    Then the page shows the heading "Checkout"
    When the customer fills in the delivery address
    And I show a note:
      """
      Vault encrypts the delivery address before the shop stores it.
      """
    And I sleep 5 seconds
    And I press "Place order and pay"
    Then the order is placed
    When I show a note:
      """
      The payment provider is another site. The card number goes to it, not to the shop.
      """
    And I fill in "Card number" with "4242424242424242"
    And I sleep 5 seconds
    When the customer pays with the card "4242424242424242"
    Then the card is taken for processing
    And the order becomes "paid"
    When I show a note:
      """
      Out of sight: the provider told the shop in a signed webhook. The shop checked the signature.
      """
    And I sleep 6 seconds
    Then the letter of the paid order lists 1 of "BK-035", "54.90" EUR in all
    When I show a note:
      """
      Out of sight: the letter of the paid order arrived. bddkit read it: 1 x BK-035, 54.90 EUR.
      """
    And I sleep 6 seconds
