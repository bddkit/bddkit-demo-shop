Feature: Cart and checkout steps

  Scenario: I put the product "{path:text}" into the cart
    Opens the product page and presses its button.

    Given I am on "/product/<<path>>"
    And the page says "SKU"
    When I press "Add to cart"
    Then the page says "In your cart"

  Scenario: the shop announces "{text:text}"
    Waits for the text in the region that a screen reader hears and the eye does not see.

    Given I expect the next assertion to pass within "10" seconds
    Then the "main + [role=status]" element should contain "<<text>>"

  Scenario: the quantity has its label on a phone
    A wide page has the head of the table instead.

    When I execute the script "const shown = document.querySelector('main .lines label').getBoundingClientRect().width > 20; return shown === window.innerWidth < 820 ? 'right' : 'label shown: ' + shown"
    Then variable "script_result" should be equal to "right"

  Scenario: a cart line gets a name with no place to break
    The seeded names all have spaces.

    When I execute the script "document.querySelector('main .lines .item a').textContent = 'W'.repeat(80)"

  Scenario: I remove a line from the middle of the cart
    Scrolls to its button first, and keeps where that was.

    When I execute the script "const button = document.querySelectorAll('main .lines tbody button')[24]; button.scrollIntoView({block: 'center'}); window.was = Math.round(scrollY); button.click()"

  Scenario: the page stayed where it was, with the focus on the next line
    Reads once, after the shop has said what it did.

    When I execute the script "const at = Math.round(scrollY); return at > 0 && at === window.was && document.activeElement.matches('main .lines .item a') ? 'stayed' : 'from ' + window.was + ' to ' + at + ', focus on ' + document.activeElement.tagName"
    Then variable "script_result" should be equal to "stayed"

  Scenario: the customer fills in the delivery address
    Types the address into the checkout form.

    When I fill in "Full name" with "Ada Lovelace"
    And I fill in "Address" with "12 Brivibas iela"
    And I fill in "City" with "Riga"
    And I fill in "Postcode" with "LV-1010"
    And I select "Latvia" from "Country"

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

  Scenario: the customer puts {quantity:uint} of "{sku:text}" into the cart
    Finds the product by its SKU, adds it and sets the quantity. For a cart with no other line.

    Given I am on "/search?q=<<sku>>"
    And the page says "No. <<sku>>"
    When I click on ".grid a"
    Then the page says "Add to cart"
    When I press "Add to cart"
    Then the page says "In your cart"
    When I am on "/cart"
    And I select "<<quantity>>" from "main select"
    Then I expect the next assertion to pass within "10" seconds
    And the "header" element should contain "Cart (<<quantity>>)"

  @exports(guest_sku,guest_quantity)
  Scenario: a guest puts {quantity:uint} of "{sku:text}" into a new cart
    The same clicks before a login. The browser has no cart yet.

    Given the customer puts <<quantity>> of "<<sku>>" into the cart
    And set variable "guest_sku" to "<<sku>>"
    And set variable "guest_quantity" to "<<quantity>>"

  Scenario: the customer takes over the guest's cart
    The login took it over, so there is nothing to press: the customer looks at the cart.

    When I am on "/cart"

  @imports(guest_sku,guest_quantity)
  Scenario: the cart takes over the items
    Checks that the guest's line is in the customer's cart.

    Then the page says "Check out"
    And the "main a[href$='sku=<<guest_sku>>']" element should be visible
    And the "main select" field should contain "<<guest_quantity>>"
    And the "header" element should contain "Cart (<<guest_quantity>>)"

  @exports(cart_secret)
  Scenario: a guest fills a new cart with 50 different items
    One of each from "EL-001" to "EL-050", sent by the page's own requests: by clicks it would take too long.

    When I execute the script:
      """
      return (async () => {
        let token;
        for (let n = 1; n <= 50; n++) {
          const headers = { 'content-type': 'application/json' };
          if (token) headers['x-cart-token'] = token;
          const sku = 'EL-' + String(n).padStart(3, '0');
          const answer = await fetch('/api/v1/cart/items/' + sku, { method: 'PUT', headers, body: JSON.stringify({ quantity: 1 }) });
          if (!answer.ok) return 'refused ' + answer.status + ' ' + sku;
          token ??= answer.headers.get('x-cart-token');
        }
        return token;
      })()
      """
    Then variable "script_result" should match "^[0-9a-f]+$"
    And set variable "cart_secret" to "<<script_result>>"
