Feature: A run that pauses Vault and waits

  Killed while it waits by ../maintenance/killed_run.feature.

  Scenario: Vault stays paused while the run waits
    The guard is the only thing that can unpause Vault once this run is killed.

    Given I start the "vault guard" process running "exec sh acceptance/maintenance/guard.sh vault"
    And I expect the next assertion to pass within 10 seconds
    Then the "vault guard" process output contains "ready"
    When I run the command "docker compose pause vault"
    Then the command exit code is 0
    And I run the command "sleep 60"
