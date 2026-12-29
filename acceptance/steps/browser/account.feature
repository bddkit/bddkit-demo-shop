Feature: Account steps

  The customer's steps of the API suite, by clicks.

  @exports(customer_email,customer_password)
  Scenario: a registered customer
    Fills in the registration form with a unique address. The address is not confirmed yet.

    # A unique address and password, so that runs do not collide.
    Given set variable "customer_email" to "ada-<<unique()>>@example.com"
    And set variable "customer_password" to "<<unique()>>-Lovelace"
    And I am on "/register"
    When I fill in "Email" with "<<customer_email>>"
    And I fill in "Name" with "Ada Lovelace"
    And I fill in "Phone" with "+371 20000000"
    And I fill in "Password" with "<<customer_password>>"
    And I press "Create account"
    # Not by the heading: the form that leaves has one too, and it goes stale while it is read.
    Then the page says "Check your letters"

  @imports(code)
  Scenario: the customer enters the code
    Types the code into the form that follows registration.

    When I fill in "Code from the letter" with "<<code>>"
    And I press "Confirm address"
    # The buttons are busy until the shop has answered.
    And I execute the script "return new Promise((done) => { const look = () => document.querySelector('main button:disabled') ? setTimeout(look, 50) : done(); setTimeout(look, 50); })"

  @imports(customer_email)
  Scenario: the customer confirms the address with the code from the letter
    Reads the code and enters it.

    Given the customer reads the code from the letter
    When the customer enters the code

  Scenario: the customer enters a wrong code
    Sends a code that cannot be right.

    # Not six digits, so it can never be the code of the letter.
    Given set variable "code" to "wrong!"
    When the customer enters the code

  @imports(customer_email)
  Scenario: the customer asks for a new code
    Asks for another code and waits for its letter.

    When I press "Send a new code"
    Then the page says "a new one is on its way"
    Given I use "mailpit" api
    And the query parameter "query" is "to:<<customer_email>>"
    # Waits for the second letter, so that the next read finds the new code.
    When I request "/api/v1/search" using HTTP GET
    And I expect the next assertion to pass within 10 seconds
    Then the JSON node "messages" should have at least 2 elements
    Given I use "shop" api

  Scenario: the address is confirmed
    The login form says so.

    Then the page says "Your address is confirmed"

  @imports(customer_email,customer_password)
  Scenario: the customer logs in
    The address is already in the form that follows the confirmation.

    Then the "Email" field should contain "<<customer_email>>"
    When I fill in "Password" with "<<customer_password>>"
    And I press "Log in"
    Then the page says "Customer number"

  @imports(customer_email)
  Scenario: the customer sees the profile
    The profile holds the data given at registration, and the customer number.

    Then the page says "<<customer_email>>"
    And the page says "Ada Lovelace"
    And the page says "+371 20000000"
    And the page says "Customer number"

  @imports(customer_email,customer_password)
  Scenario: the customer fills in the login form
    Types both fields of the form on the page and sends it.

    When I fill in "Email" with "<<customer_email>>"
    And I fill in "Password" with "<<customer_password>>"
    And I press "Log in"

  Scenario: the second tab shows "{text:text}"
    Waits for the text in the tab that a script opened.

    When I execute the script "return new Promise((done) => { const until = Date.now() + 10000; const look = () => { const main = window.second.document.querySelector('main'); const text = main ? main.textContent : ''; if (text.includes('<<text>>')) done('yes'); else if (Date.now() > until) done(text); else setTimeout(look, 100); }; look(); })"
    Then variable "script_result" should be equal to "yes"

  Scenario: the shop forgets the session
    Gives the stored session an id that the shop does not know, as after a restart of the shop.

    When I execute the script "return new Promise((done) => { const open = indexedDB.open('shop'); open.onsuccess = () => { const change = open.result.transaction('state', 'readwrite'); const state = change.objectStore('state'); const read = state.get('session'); read.onsuccess = () => state.put({ ...read.result, id: '00000000000000000000000000000000' }, 'session'); change.oncomplete = () => done(); }; })"

  Scenario: the session runs out
    Sets the end of the stored session into the past, as after a long break.

    When I execute the script "return new Promise((done) => { const open = indexedDB.open('shop'); open.onsuccess = () => { const change = open.result.transaction('state', 'readwrite'); const state = change.objectStore('state'); const read = state.get('session'); read.onsuccess = () => state.put({ ...read.result, expiresAt: 0 }, 'session'); change.oncomplete = () => done(); }; })"

  Scenario: the password is refused as too short
    The page stays, and the line under the field says why.

    When I execute the script "const p = document.querySelector('input[type=password]'); return location.pathname + ' ' + p.validity.tooShort + ' ' + (document.getElementById(p.getAttribute('aria-describedby'))?.textContent ?? '')"
    Then variable "script_result" should be equal to "/register true At least 8 characters."
