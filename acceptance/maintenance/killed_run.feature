@serial(maintenance)
Feature: A run killed while Vault is paused

  A run killed with SIGKILL gets no chance to end its scenarios. The guard process notices that its `bddkit` is gone and unpauses Vault by itself.

  Scenario: Vault is unpaused after the run that paused it is killed
    A second run pauses Vault and is killed while it waits.

    # Safety net of this run

    Given I start the "vault guard" process running "exec sh acceptance/maintenance/guard.sh vault"
    And I expect the next assertion to pass within 10 seconds
    Then the "vault guard" process output contains "ready"

    # A second run, which pauses Vault and waits
    # The shell prints its process id and then becomes that bddkit.

    Given I start the "second run" process running "echo $$; exec bddkit run --config acceptance/killed-run/bddkit.yaml"
    And I expect the next assertion to pass within 10 seconds
    Then the "second run" process output matches "^\d+\n"
    And extract "^(\d+)" from the "second run" process output as "second_run"
    When I request "/healthz" using HTTP GET
    And I expect the next assertion to pass within 20 seconds
    Then the response code is 503

    # Killed
    # The second run has no chance to clean up.

    Then the "second run" process should be running
    When I run the command "kill -KILL <<second_run>>"
    Then the command exit code is 0
    When I request "/healthz" using HTTP GET
    And I expect the next assertion to pass within 15 seconds
    Then the response code is 200
