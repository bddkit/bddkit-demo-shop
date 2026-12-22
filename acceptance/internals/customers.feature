Feature: What the shop stores about a customer

  Scenario: Personal data is encrypted under the customer id
    Given a registered customer
    When I extract "email_enc" from "customers" with "id: <<customer_id>>" as "stored_email"
    And I extract "name_enc" from "customers" with "id: <<customer_id>>" as "stored_name"
    And I extract "phone_enc" from "customers" with "id: <<customer_id>>" as "stored_phone"
    And I extract "srp_verifier_enc" from "customers" with "id: <<customer_id>>" as "stored_verifier"
    Then variable "stored_email" should match "^vault:v\d+:"
    And variable "stored_name" should match "^vault:v\d+:"
    And variable "stored_phone" should match "^vault:v\d+:"
    And variable "stored_verifier" should match "^vault:v\d+:"
    Given I use "shop" vault
    Then vault transit key "shop-pii" should decrypt "<<stored_email>>" to "<<customer_email>>" with context "<<customer_id>>"
    And vault transit key "shop-pii" should not decrypt "<<stored_email>>" with context "<<uuid()>>"

  Scenario: An expired code
    Given a registered customer
    When I update "email_confirmations" with "expires_at: 2000-01-01T00:00:00Z" where "customer_id: <<customer_id>>"
    And the customer confirms the address with the code from the letter
    Then the code is refused as expired

  Scenario: A confirmed customer keeps no code
    Given a registered customer
    When the customer confirms the address with the code from the letter
    Then the address is confirmed
    And I should have "customers" with "id: <<customer_id>>, status: confirmed"
    And I should not have "email_confirmations" with "customer_id: <<customer_id>>"
