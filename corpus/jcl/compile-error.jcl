//JRCOMPE  JOB (ACCT),'JES-READER COMPILE',CLASS=A,MSGCLASS=H,
//             MSGLEVEL=(1,1),NOTIFY=&SYSUID
//*--------------------------------------------------------------------
//* CASE compile error: an undefined data name used twice
//* (IGYPS2121-S, "Same message on line") and an incomplete condition
//* (IGYPS2096-S). The COBOL step ends with RC 12, LKED and GO do not
//* run.
//*--------------------------------------------------------------------
//COBRUN   EXEC IGYWCLG
//COBOL.SYSIN DD *
       IDENTIFICATION DIVISION.
       PROGRAM-ID. JRCOMPE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01  WS-FLAG             PIC X VALUE 'N'.
       01  WS-OUT              PIC X(10).
       PROCEDURE DIVISION.
           PERFORM UNTIL WS-FLAG =
               MOVE 'Y' TO WS-FLAG
           END-PERFORM
           MOVE WS-INN TO WS-OUT
           MOVE WS-INN TO WS-OUT
           GOBACK.
/*
