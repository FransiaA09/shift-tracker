# Golden cases: hours engine and gross totals (T2.2, T2.6)

Each JSON file is one hand-calculated case run by
`crates/rules/tests/golden_hours.rs`. Instants carry an explicit UTC offset,
so clock-change cases are unambiguous. Money in shekel strings (inputs) and
integer agorot (expected). The hand calculation is in each file's `working`.

Payslip goldens (amounts only, no identifiers) are added at T3.5.
