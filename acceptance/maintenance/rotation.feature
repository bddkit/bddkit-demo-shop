@serial(maintenance)
Feature: Rotation of the key of personal data

  The key is rotated while the shop runs, and the stored ciphertexts are moved to its new version. Version numbers come from Vault, so the run can be repeated.

  Scenario: Old ciphertexts die and the customer still logs in
    Given a registered customer
    When the customer confirms the address with the code from the letter
    Then the address is confirmed
    When I extract "email_enc" from "customers" with "id: <<customer_id>>" as "old_email"
    And I rotate vault transit key "shop-pii"
    And set variable "version" to "<<vault_transit_key_version>>"
    And I run the command "docker compose exec -T shop shop pii rewrap"
    Then the command exit code is 0
    And the command output matches "^rewrapped rows: [1-9]\d*"
    When I extract "email_enc" from "customers" with "id: <<customer_id>>" as "new_email"
    Then vault transit ciphertext "<<new_email>>" should use key version <<version>>
    And vault transit key "shop-pii" should decrypt "<<old_email>>" to "<<customer_email>>" with context "<<customer_id>>"
    When I run the command "docker compose exec -T shop shop pii rewrap"
    Then the command exit code is 0
    And the command output equals:
      """
      rewrapped rows: 0
      """
    When I set vault transit key "shop-pii" min decryption version to <<version>>
    Then vault transit key "shop-pii" should not decrypt "<<old_email>>" with context "<<customer_id>>"
    And vault transit key "shop-pii" should decrypt "<<new_email>>" to "<<customer_email>>" with context "<<customer_id>>"
    # The login decrypts the verifier, the profile the rest.
    When the customer logs in
    Then the customer sees the profile
