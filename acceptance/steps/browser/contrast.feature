Feature: Forced colour steps

  Scenario: the chosen choice stands out in forced colours
    The box of the chosen size is filled with another colour than the page.

    When I execute the script "const chosen = document.querySelector('input[name=size]:checked').nextElementSibling; return matchMedia('(forced-colors: active)').matches + ' ' + (getComputedStyle(chosen).backgroundColor !== getComputedStyle(document.documentElement).backgroundColor)"
    Then variable "script_result" should be equal to "true true"

  Scenario: only the current department is underlined
    A transparent border is painted in forced colours, so the others have none.

    When I execute the script "return [...document.querySelectorAll('header nav a')].map(a => getComputedStyle(a).borderBottomWidth + (a.hasAttribute('aria-current') ? ' current' : '')).join(', ')"
    Then variable "script_result" should be equal to "0px, 3px current, 0px, 0px"

  Scenario: "{selector:text}" has a border in forced colours
    Without one a filled button looks like plain text.

    When I execute the script "const s = getComputedStyle(document.querySelector('<<selector>>')); return s.borderStyle + ' ' + s.borderWidth"
    Then variable "script_result" should be equal to "solid 1px"

  Scenario: each plate has a rule of its own in forced colours
    The rules between plates are a background colour, which forced colours replace.

    When I execute the script "const s = getComputedStyle(document.querySelector('.plate')); return s.outlineStyle + ' ' + s.outlineWidth"
    Then variable "script_result" should be equal to "solid 1px"
