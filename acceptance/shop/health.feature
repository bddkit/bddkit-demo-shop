Feature: Health

  The quickest check that the stand is up.

  Scenario: The shop answers
    The shop says it is healthy only when Postgres and Vault answer.

    Then the shop is up
