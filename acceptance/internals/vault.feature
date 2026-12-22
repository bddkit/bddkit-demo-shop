Feature: What the shop may do in Vault

  Logged in with the shop's own AppRole, so its policy is what is checked.

  Background:
    Given I use "shop" vault

  Scenario: The shop encrypts and decrypts personal data
    Then vault should allow "update" on "transit/encrypt/shop-pii"
    And vault should allow "update" on "transit/decrypt/shop-pii"
    And vault should allow "update" on "transit/rewrap/shop-pii"
    And vault should allow "read" on "transit/keys/shop-pii"
    And vault should allow "update" on "transit/hmac/shop-email-index"

  Scenario: A typo in a key name does not create a key
    Then vault should deny "create" on "transit/encrypt/shop-pii"
    And vault should deny "create, update" on "transit/encrypt/shop-pi"

  Scenario: The shop cannot rotate a key
    Then vault should deny "create, update" on "transit/keys/shop-pii/rotate"
    And vault should deny "create, update" on "transit/keys/shop-email-index/rotate"

  Scenario: The shop cannot delete or reconfigure a key
    Then vault should deny "create, update, delete" on "transit/keys/shop-pii"
    And vault should deny "create, update" on "transit/keys/shop-pii/config"
    And vault should deny "delete" on "transit/keys/shop-email-index"
