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

  Scenario: the page has not jumped while it loaded
    The browser's own measure of layout shift since the page was opened, all shifts counted. 0.1 and more is a jump.

    When I execute the script "return new Promise(done => { let sum = 0; new PerformanceObserver(list => list.getEntries().forEach(e => sum += e.value)).observe({type: 'layout-shift', buffered: true}); setTimeout(() => done(sum < 0.1 ? 'still' : 'shifted by ' + sum.toFixed(3)), 200); })"
    # A failed comparison keeps no picture by itself.
    And I take a screenshot
    Then variable "script_result" should be equal to "still"

  Scenario: the shop's files are compressed and its assets are kept, and the API is neither
    Asks for them from the page, as a browser does.

    When I execute the script:
      """
      const ask = async (url) => {
        const r = await fetch(url, {cache: 'no-store'});
        return [r.status, r.headers.get('content-encoding') ?? 'plain', r.headers.get('cache-control') ?? 'none'].join(' ');
      };
      return Promise.all([
        ask(document.querySelector('script[type=module]').src),
        ask(document.querySelector('link[rel=stylesheet]').href),
        ask('/'),
        ask('/assets/no-such-file.js'),
        ask('/api/v1/products'),
      ]).then(answers => answers.join(', '));
      """
    Then variable "script_result" should be equal to "200 gzip public, max-age=31536000, immutable, 200 gzip public, max-age=31536000, immutable, 200 gzip no-cache, 404 plain no-cache, 200 plain none"

  Scenario: the tab has an icon
    The page names it, and the shop serves it as a picture.

    When I execute the script "const link = document.querySelector('link[rel=icon]'); return link ? fetch(link.href).then(r => r.status + ' ' + r.headers.get('content-type')) : 'no icon'"
    Then variable "script_result" should be equal to "200 image/svg+xml"
