# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

Shoppers. The shop is designed as a real shop for people who come to find a product and buy it, on a phone or a desktop. That it also serves as the demo target of [bddkit](https://github.com/bddkit/bddkit) is a side effect and does not steer the design.

## Product Purpose

A visitor finds a product, registers, pays for it at the payment provider and sees the paid order. Success is that whole path completed without doubt about what happened at any step.

## Positioning

An ordinary general shop for electronics, books, clothing and home goods, with a login in which the password never leaves the page.

## Operating Context

- Catalog: home page, category pages, search by name or SKU, filters, sorting, product page with sizes and colours, sold-out variants.
- Accounts: registration, a code sent by letter, login, profile, logout. A login is shared by all tabs.
- Buying: a guest's cart survives the login, delivery and VAT in EUR, free delivery from 100.00 EUR, checkout with an address.
- Payment happens on another company's site, Tollgate Pay, with test cards. The customer waits there for the result; a decline is shown with another try.
- Orders: list, status that changes by itself, cancelling, time left to pay.
- Outages of Vault or the provider are shown to the customer in words, and nothing typed is lost.

## Capabilities and Constraints

- English only. Light and dark themes. Desktop and phone width.
- The payment page belongs to another company: its own look, sharing no code or style with the shop.
- Content Security Policy: own scripts only, nothing inline.
- No test hooks: pages are found by their text, labels and roles.
- Out of scope: real letters, rate limits, saved addresses, refunds, password change, other languages.

## Brand Commitments

- The shop is called "bddkit demo shop". The payment provider is called "Tollgate Pay".
- A small note says that the shop is a demo.
- Product pictures are our own SVG drawings, one drawing per kind of product, varied by the product's data. No photographs.

## Evidence on Hand

200 seeded products of 20 kinds with names, descriptions, prices from 8.90 to 1,899.00 EUR, attributes and stock, in `seed/products.yaml`. There are no reviews, ratings, testimonials or photographs, and none are to be invented.

## Accessibility & Inclusion

WCAG 2 A and AA with no `axe-core` violations. Forms work with a password manager and with the keyboard alone.
