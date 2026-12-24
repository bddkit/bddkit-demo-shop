Feature: What the services may do in Vault

  Logged in with a service's own AppRole, so its policy is what is checked.

  Background:
    The questions are asked with the token of the shop's own AppRole, unless a scenario switches to the provider's.

    Given I use "shop" vault

  Scenario: The shop encrypts and decrypts personal data
    Everything the shop needs for its work is allowed.

    Then vault should allow "update" on "transit/encrypt/shop-pii"
    And vault should allow "update" on "transit/decrypt/shop-pii"
    And vault should allow "update" on "transit/rewrap/shop-pii"
    And vault should allow "read" on "transit/keys/shop-pii"
    And vault should allow "update" on "transit/hmac/shop-email-index"

  Scenario: A typo in a key name does not create a key
    Vault creates a key on the first encryption when the policy permits `create`. This policy does not.

    Then vault should deny "create" on "transit/encrypt/shop-pii"
    And vault should deny "create, update" on "transit/encrypt/shop-pi"

  Scenario: The shop cannot rotate a key
    Rotation is a job for an operator.

    Then vault should deny "create, update" on "transit/keys/shop-pii/rotate"
    And vault should deny "create, update" on "transit/keys/shop-email-index/rotate"

  Scenario: The shop cannot delete or reconfigure a key
    A compromised shop cannot destroy the data or weaken its protection.

    Then vault should deny "create, update, delete" on "transit/keys/shop-pii"
    And vault should deny "create, update" on "transit/keys/shop-pii/config"
    And vault should deny "delete" on "transit/keys/shop-email-index"

  Scenario: The shop reads the payment secrets and nothing else in KV
    The secrets shared with the payment provider are read-only to the shop.

    Then vault should allow "read" on "secret/shop/payment"
    And vault should deny "create, update, patch, delete" on "secret/shop/payment"
    And vault should deny "read" on "secret/shop/other"
    And vault should deny "read, list" on "secret/shop"

  Scenario: The payment provider reads the payment secrets and nothing else in KV
    The provider's own AppRole is as narrow.

    Given I use "payment" vault
    Then vault should allow "read" on "secret/shop/payment"
    And vault should deny "create, update, patch, delete" on "secret/shop/payment"
    And vault should deny "read" on "secret/shop/other"
    And vault should deny "update" on "transit/decrypt/shop-pii"
