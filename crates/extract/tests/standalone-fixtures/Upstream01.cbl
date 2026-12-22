       IDENTIFICATION DIVISION.
       PROGRAM-ID. TESTPROG.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  WS-TOTALS.
           05  WS-COUNT            PIC 9(4) VALUE ZERO.
           88  WS-DONE             VALUE 'Y'.
       77  WS-FLAG                 PIC X.
       COPY CVACT01Y.
       PROCEDURE DIVISION.
       MAIN-SECTION SECTION.
       0000-MAIN.
           PERFORM 1000-INIT
           PERFORM 2000-PROCESS THRU 2000-EXIT
           CALL 'CBACT01C' USING WS-TOTALS
           CALL WS-FLAG
           GO TO 9999-END
           .
       1000-INIT.
           MOVE ZERO TO WS-COUNT.
       2000-PROCESS.
           EXEC CICS LINK PROGRAM('COCOM01C') COMMAREA(WS-TOTALS)
           END-EXEC.
       2000-EXIT.
           EXIT.
       9999-END.
           GOBACK.
