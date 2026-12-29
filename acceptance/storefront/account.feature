Feature: Account pages
  What only a browser can show of registration, login and the profile.

  Background:
    Given the shop is up

  Scenario Outline: A wrong code, then the right one, <browser>
    Given I use "<browser>" browser
    When I am on "/register"
    Then the page shows the heading "Create an account"
    And the page says "nothing is shipped and no money moves"
    And the page fits the window
    And the page has no accessibility violations
    And the browser console should have no errors
    When a registered customer
    Then the page fits the window
    And the page has no accessibility violations
    When the customer enters a wrong code
    Then the page says "That code is not right"
    And the page fits the window
    And the page has no accessibility violations
    When the customer confirms the address with the code from the letter
    Then the address is confirmed
    And the page fits the window
    And the page has no accessibility violations
    When the customer logs in
    Then the customer sees the profile
    And the "header" element should contain "Your account"
    And the page fits the window
    And the page has no accessibility violations
    When I press "Log out"
    Then the page says "You are logged out"
    And the "header" element should contain "Log in"

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |

  Scenario Outline: Every refusal has its own words, <browser>
    Given I use "<browser>" browser
    And a registered customer

    # An address that is not confirmed

    When I am on "/login"
    And the customer fills in the login form
    Then the page says "Your address is not confirmed yet"

    # No attempts left, then a new code

    When I follow "Enter the code from the letter"
    Then the page says "Check your letters"
    And the "Email" field should contain "<<customer_email>>"
    When the customer enters a wrong code
    Then the page says "That code is not right"
    When the customer enters a wrong code
    And the customer enters a wrong code
    And the customer enters a wrong code
    And the customer enters a wrong code
    And the customer enters a wrong code
    Then the page says "No attempts are left"
    And the page fits the window
    And the page has no accessibility violations
    When the customer asks for a new code
    And the customer confirms the address with the code from the letter
    Then the address is confirmed

    # A wrong password

    When I fill in "Password" with "not the password"
    And I press "Log in"
    Then the page says "The address or the password is wrong"
    And the "Email" field should contain "<<customer_email>>"

    # A taken address

    When I am on "/register"
    And I fill in "Email" with "<<customer_email>>"
    And I fill in "Name" with "Charles Babbage"
    And I fill in "Phone" with "+371 20000001"
    And I fill in "Password" with "seven77"
    And I press "Create account"
    Then the password is refused as too short
    And I fill in "Password" with "another password"
    And I press "Create account"
    Then the page says "This address already has an account"
    And the "Name" field should contain "Charles Babbage"
    And the page fits the window
    And the page has no accessibility violations

    Examples:
      | browser       |
      | desktop-light |
      | phone-dark    |

  Scenario: The stored key cannot be exported
    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    When I execute the script "return new Promise((done) => { const open = indexedDB.open('shop'); open.onsuccess = () => { const read = open.result.transaction('state').objectStore('state').get('session'); read.onsuccess = async () => { const { key } = read.result; const tried = ['raw', 'jwk'].map((format) => crypto.subtle.exportKey(format, key).then(() => 'exported', (error) => error.name)); done([key.extractable, ...(await Promise.all(tried))].join(' ')); }; }; })"
    Then variable "script_result" should be equal to "false InvalidAccessError InvalidAccessError"

  Scenario: What the form sent is a ciphertext that Vault decrypts
    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer sees the profile

    # The customer number of the profile finds the row, which holds no readable address.

    When I read the "xpath=//th[text()='Customer number']/following-sibling::td" element text as "customer_id"
    And I extract "email_enc" from "customers" with "id: <<customer_id>>" as "stored_email"
    And I extract "name_enc" from "customers" with "id: <<customer_id>>" as "stored_name"
    And I extract "phone_enc" from "customers" with "id: <<customer_id>>" as "stored_phone"
    Then variable "stored_email" should match "^vault:v\d+:"
    And variable "stored_name" should match "^vault:v\d+:"
    And variable "stored_phone" should match "^vault:v\d+:"
    And vault transit key "shop-pii" should decrypt "<<stored_email>>" to "<<customer_email>>" with context "<<customer_id>>"
    And vault transit key "shop-pii" should decrypt "<<stored_name>>" to "Ada Lovelace" with context "<<customer_id>>"
    And vault transit key "shop-pii" should decrypt "<<stored_phone>>" to "+371 20000000" with context "<<customer_id>>"

  Scenario: A second tab is logged in, and logged out with the first
    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the address is confirmed

    # From here on only clicks: a load of this tab would lose the handle of the other.
    # The other tab waits on the login form, and leaves it when this one logs in.

    When I execute the script "window.second = window.open('/login?next=%2Faccount')"
    Then the second tab shows "New here?"
    When the customer logs in
    Then the second tab shows "<<customer_email>>"
    When I press "Log out"
    Then the page says "You are logged out"
    And the second tab shows "Log in"

  Scenario Outline: A session that ends keeps the page, <browser>
    Given I use "<browser>" browser
    And a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in

    # On the profile: the login form takes its place, at the same address.

    When the shop forgets the session
    And I follow "Books"
    And I follow "Your account"
    Then the page says "Your session has ended. Log in again to return to your account"
    And I should be on "/account"
    And the page fits the window
    And the page has no accessibility violations
    When the customer fills in the login form
    Then the customer sees the profile

    # Elsewhere the page stays, with a way to the login form and back.

    When I am on "/product/saffron-jacket"
    Then the page shows the heading "Saffron Jacket"
    When the shop forgets the session
    And I press "Add to cart"
    Then the page says "Your session has ended. Log in again to return to Saffron Jacket"
    And the page says "Nothing was added"
    And I should be on "/product/saffron-jacket"
    And the page fits the window
    And the page has no accessibility violations
    When I follow "Log in again"
    And the customer fills in the login form
    Then the page says "CL-012"

    # A session that ran out by its time, found by the next load of a public page.

    When the session runs out
    And I am on "/product/saffron-jacket"
    Then the page says "Your session has ended"
    And the page says "CL-012"
    And I should be on "/product/saffron-jacket"

    Examples:
      | browser       |
      | desktop-light |
      | desktop-dark  |
      | phone-light   |
      | phone-dark    |

  Scenario: A login that interrupted a checkout returns to it
    Given a registered customer
    And the customer confirms the address with the code from the letter
    When I am on "/login?next=%2Fcart"
    And the customer fills in the login form
    Then the page says "Cart"
    And I should be on "/cart"
