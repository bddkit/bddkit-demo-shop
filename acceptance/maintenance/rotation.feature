@serial(maintenance)
Feature: Rotation of the key of personal data

  The key is rotated while the shop runs, and the stored ciphertexts are moved to its new version. Version numbers come from Vault, so the run can be repeated.

  Scenario: Old ciphertexts die and the customer still logs in
    A key rotation from start to end, without stopping the shop.

    # A customer with data under the current key

    Given a registered customer
    When the customer confirms the address with the code from the letter
    Then the address is confirmed
    When I extract "email_enc" from "customers" with "id: <<customer_id>>" as "old_email"

    # Rotation
    # The stored ciphertexts are moved to the new version of the key.

    And I rotate vault transit key "shop-pii"
    And set variable "version" to "<<vault_transit_key_version>>"
    And I run the command "docker compose exec -T shop shop pii rewrap"
    Then the command exit code is 0
    And the command output matches "^rewrapped rows: [1-9]\d*"
    When I extract "email_enc" from "customers" with "id: <<customer_id>>" as "new_email"
    Then vault transit ciphertext "<<new_email>>" should use key version <<version>>
    # The old ciphertext is still readable until the minimum version is raised.
    And vault transit key "shop-pii" should decrypt "<<old_email>>" to "<<customer_email>>" with context "<<customer_id>>"
    # A second pass finds nothing left to move.
    When I run the command "docker compose exec -T shop shop pii rewrap"
    Then the command exit code is 0
    And the command output equals:
      """
      rewrapped rows: 0
      """

    # Old versions are switched off

    When I set vault transit key "shop-pii" min decryption version to <<version>>
    Then vault transit key "shop-pii" should not decrypt "<<old_email>>" with context "<<customer_id>>"
    And vault transit key "shop-pii" should decrypt "<<new_email>>" to "<<customer_email>>" with context "<<customer_id>>"

    # The customer notices nothing
    # The login decrypts the verifier, the profile the rest.

    When the customer logs in
    Then the customer sees the profile

  Scenario: The delivery address moves to the new key too
    An order can still be read after the old key version is retired.

    # An order with an address under the current key

    Given a registered customer
    And the customer confirms the address with the code from the letter
    And the customer logs in
    And the customer puts 1 of "BK-035" into the cart
    When the customer orders the cart
    Then the order is placed
    When I extract "address_enc" from "orders" with "id: <<order_id>>" as "old_address"

    # Rotation

    And I rotate vault transit key "shop-pii"
    And set variable "version" to "<<vault_transit_key_version>>"
    And I run the command "docker compose exec -T shop shop pii rewrap"
    Then the command exit code is 0
    When I extract "address_enc" from "orders" with "id: <<order_id>>" as "new_address"
    Then vault transit ciphertext "<<new_address>>" should use key version <<version>>

    # Old versions are switched off

    When I set vault transit key "shop-pii" min decryption version to <<version>>
    Then vault transit key "shop-pii" should not decrypt "<<old_address>>" with context "<<customer_id>>"
    When the customer opens the order
    Then the order is shown with its address
