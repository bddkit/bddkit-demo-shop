Feature: Catalog page steps

  Scenario: the page says "{text:text}"
    Waits for the text to appear in the page's content.

    Given I expect the next assertion to pass within "10" seconds
    Then the "main" element should contain "<<text>>"

  Scenario: I open the filters
    On a phone the filters are closed until they are asked for.

    When I execute the script "const d = document.querySelector('main details'); if (!d.open) d.querySelector('summary').click()"

  Scenario: I go back
    The browser's Back button.

    When I execute the script "history.back()"

  Scenario: the address ends with "{query:text}"
    Checks the query of the address, which holds what the page shows.

    When I execute the script "return decodeURIComponent(location.search)"
    Then variable "script_result" should be equal to "<<query>>"

  Scenario: the choice "{choice:text}" is sold out and cannot be chosen
    Finds the radio button by its label, clicks it and looks again.

    When I execute the script "const radio = [...document.querySelectorAll('input[type=radio]')].find(i => i.labels[0].textContent.startsWith('<<choice>>')); radio.click(); return radio.labels[0].textContent + ', ' + (radio.disabled ? 'disabled' : 'enabled') + ', ' + (radio.checked ? 'chosen' : 'not chosen')"
    Then variable "script_result" should be equal to "<<choice>> sold out, disabled, not chosen"

  Scenario: the choice "{choice:text}" is chosen
    Finds the radio button by its label.

    When I execute the script "return [...document.querySelectorAll('input[type=radio]:checked')].map(i => i.labels[0].textContent).join(' ')"
    Then variable "script_result" should be equal to "<<choice>>"

  Scenario: I choose "{choice:text}"
    Clicks a radio button by its label.

    When I execute the script "[...document.querySelectorAll('label')].find(l => l.textContent === '<<choice>>').click()"

  Scenario: the focus is on the heading
    Where a reader of the screen starts after following a link.

    When I execute the script "return document.activeElement.tagName + ' ' + (scrollY === 0 ? 'at the top' : 'scrolled to ' + scrollY)"
    Then variable "script_result" should be equal to "H1 at the top"

  Scenario: the focus is still on "{button:text}"
    Where a keyboard user is after pressing a button that stayed.

    When I execute the script "return document.activeElement.textContent"
    Then variable "script_result" should be equal to "<<button>>"

  Scenario: I scroll to {y:uint} and follow "{link:text}"
    Clicks the link without bringing it into view, which would move the page.

    When I execute the script "scrollTo(0, <<y>>); [...document.querySelectorAll('main a')].find(a => a.textContent === '<<link>>').click()"

  Scenario: the window is scrolled to {y:uint}
    Reads the place once, after the page has said what it holds.

    When I execute the script "return String(Math.round(scrollY))"
    Then variable "script_result" should be equal to "<<y>>"
