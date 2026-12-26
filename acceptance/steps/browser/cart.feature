Feature: Cart and checkout steps

  Scenario: I put the product "{path:text}" into the cart
    Opens the product page and presses its button.

    Given I am on "/product/<<path>>"
    And the page says "SKU"
    When I press "Add to cart"
    Then the page says "In your cart"

  Scenario: the customer fills in the delivery address
    Types the address into the checkout form.

    When I fill in "Full name" with "Ada Lovelace"
    And I fill in "Address" with "12 Analytical Street"
    And I fill in "City" with "Riga"
    And I fill in "Postcode" with "LV-1010"
    And I fill in "Country code, two letters" with "LV"

  @imports(customer_id)
  Scenario: the browser has left for the payment page
    Reads where the order is paid from the shop's database, and waits until the browser is there.

    Given I expect the next assertion to pass within "10" seconds
    Then I should have "orders" with "customer_id: <<customer_id>>"
    When I extract "payment_url" from "orders" with "customer_id: <<customer_id>>" as "payment_url"
    Then variable "payment_url" should match "^https://local-demo-pay\.bddkit\.dev/pay/"
    # A failed poll takes a screenshot, which hangs for 10 seconds while the browser changes sites.
    Given I expect the next assertion to pass within "30" seconds
    Then I should be on "<<payment_url>>"

  @exports(customer_id)
  Scenario: the customer number is noted
    Takes the number from the profile, to find the customer's rows.

    When I read the "xpath=//th[text()='Customer number']/following-sibling::td" element text as "customer_id"

  Scenario: the browser holds the guest token "{token:text}"
    Puts the token of a guest's cart where the page keeps it.

    When I execute the script "return new Promise((done) => { const open = indexedDB.open('shop'); open.onsuccess = () => { const change = open.result.transaction('state', 'readwrite'); change.objectStore('state').put('<<token>>', 'guest'); change.oncomplete = () => done(); }; })"
