# Design

Direction: catalogue plates. The shop reads as a mail-order general catalogue printed in one blue ink: ruled plates, line drawings, item numbers, a price on every plate. It was picked over a floor directory with one colour per department and over shelves with hanging price tickets.

A page that needs something this file does not hold changes this file in the same pull request.

## Colour

One ink on one paper. Tokens are CSS custom properties, switched by `prefers-color-scheme`.

| Token | Light | Dark | Use |
| --- | --- | --- | --- |
| `--bg` | `#f4f7fb` | `#0c1233` | page |
| `--ink` | `#14256b` | `#e4e9ff` | text, drawing outlines, primary button fill |
| `--mute` | `#44538f` | `#b0bae6` | secondary text |
| `--rule` | `#14256b` | `#8c9be0` | rules and borders |
| `--bad` | `#b3261e` | `#ff9d94` | errors, sold out, declined |
| `--good` | `#1d6b3a` | `#8fdcab` | paid, confirmed |

Every text token is at least 6:1 on `--bg` in both themes. `--bad` and `--good` always come with words; colour is never the only signal. The primary button is `--ink` with `--bg` text.

## Type

Two families, self-hosted from the shop's own origin (both OFL), because the Content-Security-Policy allows nothing else: **Besley** for the shop name, headings and figure captions; **Libre Franklin** for everything else.

| Step | Size | Family, weight |
| --- | --- | --- |
| Masthead | `clamp(1.75rem, 4.5vw, 3.5rem)` | Besley 800 |
| Page title | `clamp(1.75rem, 3.4vw, 2.75rem)` | Besley 800 |
| Plate title | `1.1875rem` | Besley 800 |
| Price, large | `2rem` | Libre Franklin 700 |
| Body | `1rem` | Libre Franklin 400 |
| Small (item numbers, hints) | `0.875rem` | Libre Franklin 400 |

Nothing is smaller than `0.875rem`. Prices, quantities and item numbers use tabular numerals. Text runs to 65ch at most.

## Space and rules

Space steps: 4, 8, 14, 22, 28px. The sheet is at most 1240px wide with 28px side padding, 14px below 820px. Corners are square and there are no shadows. Structure comes from rules: a 5px double rule under the masthead and above the footer, 1px solid rules between plates and table rows, a 1px dotted rule between a plate's text and its price.

## Components and states

- **Masthead:** shop name, "Log in" or the profile link, "Cart (n)" ("Cart" while it is empty), then an index row with the four departments and a search field for name or SKU, which holds what the address searches for. The current department is underlined with a 3px rule. The first stop of the Tab key is a "Skip to content" link, seen only while it has the focus. The account link arrives once the session is known; a place as wide as "Log in" is held for it from the start. Below 520px at the default text size the two links have a row of their own, so that a phone's header does not grow when the longer "Your account" arrives.
- **Plate:** drawing, name, one line, then item number and price on one baseline. The whole plate links to the product; the link text is the product name. Hover and focus thicken the border to 2px. A sold-out plate says "Sold out" in `--bad` and stays a link.
- **Plate grid:** shared borders, three columns, two below 820px. A lead plate may span two rows. The last row is always filled: the last plate spans what is left.
- **Figure:** large drawing in a ruled box with an italic caption naming the item number and the colour shown.
- **Button:** full width in a form, at least 44px high. Primary is filled; secondary is a 1px border; a destructive action is secondary with `--bad` text. A busy button keeps its width, is disabled and says what it is doing ("Adding…"). "Add to cart", which stays on its page, is only marked disabled (`aria-disabled`), so that it keeps the focus.
- **Field:** visible label above, 1px border, 44px high. An error is a line in `--bad` below the field, tied to it with `aria-describedby`; typed text is kept. What the browser checks by itself (a required field, an email address, the length of a new password) is told by the browser's own message. A new password has at least 8 characters, and a line under its field says so; the page alone can hold that, since the password never leaves it. A field stands 8px under its label, clear of the focus ring.
- **Choice (size, colour):** joined boxes backed by radio buttons. Selected is filled. Sold out is struck through, disabled, and says "sold out".
- **Message:** a ruled box, 2px border in `--bad` or `--rule`, a short heading and the next step. No toast, no modal.
- **Table:** specifications, cart and order lines. Below 820px a cart line stacks, drawing on the left.
- **Status:** plain words ("Awaiting payment", "Paid", "Cancelled", "Expired") in a ruled box; "Paid" in `--good`.
- **Loading:** ruled empty plates of the final size, with "Loading" as text. The footer is not shown until the page is there, so that it is not seen to jump.
- **Tab icon:** the shop's "b" in paper on a square of light-theme ink, the same in both themes (`web/public/favicon.svg`).
- **Focus:** 3px `--ink` outline, 2px offset, on every interactive element.
- **Page title:** every page names itself in the tab's title, as "<name> - bddkit demo shop", also while it loads and when it failed. The home page is the shop's name alone.
- **A move to another page** (a link, Back, another page of a list) puts the focus on the page's heading, without an outline. A link starts at the top; Back returns to the place the reader left. Filters and sorting leave focus and scroll where they are; from a later page of a list they also go back to the first page, which is a move.
- **Forced colours:** choices, the current item and filled buttons stay told apart: a selected choice takes the system's selection colours, only the current item has an underline, a filled button has a transparent border that the theme paints, and each plate outlines itself, since the rule that shows through the grid's gaps is painted over.
- **Large text:** at twice the text size a phone does not scroll sideways; a long price in a plate or above the choices may wrap.
- **Motion:** none. A status that changes by itself is announced through `aria-live="polite"`.

## Voice

Warm, plain, short, like a shopkeeper. Buttons name their action. An error says what happened and what to do next, and what was kept ("We could not reach our vault. What you typed is still here; try again in a minute.").

## Demo note

One sentence in the footer of every page: "This is a demo shop: nothing is shipped and no money moves. It is the test target of bddkit." Registration and checkout repeat it in one short line above their primary button. The payment page lists the test cards.

## Drawings

One SVG drawing per kind of product, 20 in all: projector, tablet, monitor, laptop, television, atlas, almanac, chronicle, stories, handbook, sweater, shirt, trousers, jacket, parka, chair, kettle, shelf, rug, lamp.

- Canvas `0 0 200 200`, front view or a slight three-quarter view, the object standing on a common baseline near y=180.
- Outline in `currentColor`, 2.2 units, round joins. No outline is thinner than 2 units.
- Flat fills only: no gradients, no shading, no shadows.
- The kind is the last word of the product's slug. A kind without a drawing shows nothing.
- What the product's data changes: the fill for the colour of the variant (clothing), the fill for the material (home goods), how large the object is drawn for the screen size (tablet, monitor, laptop, television). A projector has no screen size and has one drawing.
- A book's cover prints the title and the author. Its colour, one of six, comes from the title alone, so it stays the same where the author is not known. Cover text scales with the drawing and is exempt from the minimum text size; the alternative text carries both.
- Without the value the drawing is still shown: clothing and home goods are undyed, a screen is the common size (tablet 11, monitor 27, laptop 14, television 55 inches), a cover has no author.
- Every fill has a light and a dark value, and the outline is at least 3:1 on both. They are the `--d-*` tokens of `web/src/drawing.css`; a few parts that no data changes (lamp shade, labels, screens, device bodies) have fixed ones.
- A few inner lines say what the thing is made of or how it works (buttons, seams, wave lines on a book). No scenery, no people, no text except on book covers.
- Alternative text comes from the product.
- All drawings together stay under 100 KB compressed.

## Page briefs

### Catalog and product pages (#52)

- **Home:** page title and one shopkeeper sentence for the featured shelf, then the plate grid with a lead plate, then the four departments as a ruled list with what each holds. No hero banner. The featured shelf is the first five garments by name. Its title is styled as the page title; the level-one heading is the shop's name, hidden from view because the masthead shows it.
- **Category and search:** page title with the count, filters as a ruled column on the left (a disclosure above the grid on a phone), sorting above the grid, plates, pages below. Nothing found says so and offers to clear the filters. A filter is a select with "Any", the price range is two number fields, and "Show results" applies them all at once. On a phone "Show results" closes the panel and leaves the focus on it. The closed panel says how many filters are chosen, "Filters (2)", and a "Clear the filters" link below it is there whenever one is. Sorting and pages are links. Search has the price range only, since the other filters belong to a department. 18 plates a page fill two and three columns.
- **Item number:** the SKU of the variant that the drawing shows: the one searched by SKU, else the best match of the filters that is in stock, else a sold-out match, which the plate marks "Sold out"; without filters, the first in stock by size.
- **Product:** figure on the left three fifths; name, description, price, choices, "Add to cart", specification table with the SKU on the right. When a picked size or colour changes the other one, a line below the choices says what changed and why. After an item is added, the message below the button links to the cart. On a phone the figure comes first. Unknown product and unavailable catalog are messages with a link home.

### Account pages (#53)

One column, at most 28rem, under the masthead. Registration, code from the letter (with "Send a new code"), login, profile with the customer number, logout. Headings: "Create an account", "Check your letters", "Log in", "Your account". Every refusal has its own message: under the field it is about, else above the button, with the next step as a link. The login that leads to the checkout says why it is there and that the cart is kept, unless the message of an ended session is above it. After the code the login form opens with the address filled in.

The profile is a table, with "Log out" below it, also when the profile cannot be read. Where a page needs a login, the form takes its place at the same address. An ended session is a message that names the page the customer returns to: above the login form, or above any other page, which stays, with a link to the form. A login, in this tab or another, leaves the form for the address in `next`, on this shop only, else for the profile. A logout says so above the form, in every tab. These session messages are one paragraph without a heading.

### Cart and checkout (#54)

Cart is a table: small drawing, name and variant, quantity, line total, "Remove". The quantity is a select of 1 to 10, the most a cart takes of one item. A change applies at once, and a screen reader is told of it; the line itself shows it. On a phone the select has its label, "Quantity". "Remove" leaves the page where it is, tells a screen reader what was removed and moves the focus to the name of the next line, or of the one before; there is no undo. A name with no place to break wraps. A cart of four lines or more has the total and "Check out" above the table as well, and keeps them until the page is left. Below the table come goods, delivery, total, VAT included, how much is missing to free delivery, and "Check out". An empty cart says so and links home.

Checkout is the address form, then "Your items" (a ruled row for each line with quantity, name, variant and line total) with an "Edit cart" link, then the same totals, with the demo line above "Place order and pay". The country is a select of country names; the two letters of ISO 3166-1 are sent and kept. A guest gets the login form at the same address. A button that sent an order stays busy until the page is left.

The shop learns that there is not enough of an item when the order is placed. The checkout then shows the cart's table under a message, with those lines marked "Not enough in stock"; the cart's page marks them too. The table stays until the next attempt is answered. A changed amount is a message with the old and the new total before the order can be placed again. When the shop cannot tell whether the order was written, the message says so. Every refusal takes the focus. The address typed is kept for the same customer across an ended session, and emptied for another.

A login takes the guest's cart over. Items that did not fit are named in a message above the page the login leads to, until the cart's page is left.

### The provider's payment page (#55)

Another company's site: Tollgate Pay. It shares no code, font, colour or component with the shop.

- One narrow column (24rem) centred on a neutral ground, system font, rounded 8px fields, its name set in capitals with a barrier bar drawn under it.
- Ground `#f2f2f0` / `#161616`, text `#1c1c1c` / `#ededeb`, secondary `#5a5a57` / `#b4b4af`, error `#9a2c00` / `#ffa47a`, button `#f2b705` with `#1c1c1c` text in both themes, card field ground `#fff` / `#242424`, its placeholder `0000 0000 0000 0000` in the secondary colour.
- The barrier bar is 96 by 6px: `repeating-linear-gradient(115deg, #f2b705 0 12px, <text> 12px 24px)`.
- Order of the page: name, "Order reference", "Payment to" and the shop's name, the amount large, card field, "Pay <amount>" button, a rule, the two test cards (`4242 4242 4242 4242` pays, `4000 0000 0000 0002` is declined), "Back to the shop".
- States: waiting ("Checking the card" with the button disabled), no answer to the card in 10 seconds (the card field is kept and the button works again: "Tollgate Pay did not answer. Try again."), no answer for 5 seconds while the card is checked (still waiting, with a message that the card must not be sent again), declined (message above the field, field kept), paid (back to the shop), cancelled, already paid, unknown payment (no link; says to return to the shop). A state without the card field has a heading under the amount ("Already paid", "Payment cancelled"; "Payment not found" stands alone). A known payment without a return address says to return to the shop.

### Orders (#56)

List: ruled rows with order number, date, total, status, in columns from 60em (960px at the default text size); the number links to the order. The profile links to the list. An empty list says so and links home.

Order page: status box first, then, while it awaits payment, the time left in whole minutes with "Pay" and "Cancel order", then the order number and date, the lines, the amounts and the delivery address, the country by its name. While it awaits payment the page says that it changes by itself when a payment arrives and that a declined card was not charged; the shop does not tell the page of a decline. A paid order thanks the customer and says that the shop writes to the account's email address when an order is paid, never that a letter was sent. The page asks the shop again until the order is paid, cancelled or expired, so the status changes in place; only the status box is announced. A line that names no product has no link and no drawing. When the time is over, the buttons go, and a reader who was on one is taken to the heading. "Cancel order" asks first: a ruled box takes the place of the buttons, says that the items do not go back to the cart, and offers "Keep the order", which has the focus, and "Yes, cancel the order". A cancel leads to the list, which says "Your order was cancelled."; a refused one says why above the buttons and takes the focus, with a card that was being checked named as such. What a refusal says of an order that awaits payment is not shown once it no longer does. A guest gets the login form at the same address. An order that cannot be read says that a payment just made is not lost and that the page asks again by itself, and offers "Try again". An unknown order, or another customer's, is "Order not found" with a link to the list.
