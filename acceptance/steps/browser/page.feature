Feature: Page steps

  @exports(window)
  Scenario: I look at the window
    What the page sees of the browser: a desktop or the width, and the theme.

    # A desktop window keeps a few pixels for its frame, so only its class is named.
    When I execute the script "return (window.innerWidth >= 1000 ? 'desktop' : window.innerWidth) + ' ' + (matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light')"
    And set variable "window" to "<<script_result>>"

  Scenario: the page shows the heading "{heading:text}"
    Waits for the page to draw its main heading.

    Given I expect the next assertion to pass within "10" seconds
    Then the "main h1" element should contain "<<heading>>"

  Scenario: the header says "{text:text}"
    Waits for the header to say it: the account and the number beside "Cart" arrive after the page.

    Given I expect the next assertion to pass within "10" seconds
    Then the "header" element should contain "<<text>>"

  Scenario: the page fits the window
    Nothing sticks out to the side.

    When I execute the script "return document.documentElement.scrollWidth <= document.documentElement.clientWidth ? 'fits' : document.documentElement.scrollWidth + ' > ' + document.documentElement.clientWidth"
    # A failed comparison keeps no picture by itself.
    And I take a screenshot
    Then variable "script_result" should be equal to "fits"

  Scenario: the page has no accessibility violations
    Puts axe-core into the page and runs its WCAG 2 A and AA rules. The shop never ships axe-core.
    What axe-core cannot decide, such as contrast over an image, does not fail the step.

    # The page's policy refuses a script element; a WebDriver script is not one.
    When I run the command "cat axe.min.js"
    Then the command exit code is 0
    When I execute the script:
      """
      <<exec_stdout>>
      return axe.run(document, {runOnly: {type: 'tag', values: ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa']}})
        .then(result => result.violations.map(v => v.id + ' at ' + v.nodes.map(n => n.target.join(' ')).join(', ')).join('; ') || 'none');
      """
    # A failed comparison keeps no picture by itself.
    And I take a screenshot
    Then variable "script_result" should be equal to "none"
