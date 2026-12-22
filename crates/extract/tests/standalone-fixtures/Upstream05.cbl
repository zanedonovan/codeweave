       IDENTIFICATION DIVISION.
       PROGRAM-ID. WRITEREF.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  WS-TOTAL                 PIC S9(7)V99.
       01  WS-COUNT                 PIC 9(4).
       PROCEDURE DIVISION.
       P1.
           MOVE ZERO TO WS-TOTAL
           ADD 1 TO WS-COUNT
           COMPUTE WS-TOTAL = WS-TOTAL + 1
           SUBTRACT 1 FROM WS-COUNT
           MOVE 1 TO RETURN-CODE.
