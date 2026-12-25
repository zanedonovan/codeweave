## Design

The informational raw step captures actual process status with a guarded command under Bash errexit, writes the completed raw log/status, and exits with that same status. Missing or abnormal measurement evidence still fails the independent source-truth gate. A portable regression executes the actual workflow shell body with controlled exit codes and whitespace paths; this is not a hosted candidate run.
