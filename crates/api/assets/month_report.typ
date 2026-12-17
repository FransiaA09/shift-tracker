// Monthly report (T4.3, ADR-0005). Built from live data; every amount is an estimate (הערכה).
// All user text (workplace names, notes) arrives as data from data.json and is never spliced
// into markup. Numbers, times and amounts are pre-formatted by the API and set in LTR boxes so
// the bidi algorithm cannot reorder them (spike T2.8 lesson).
#let d = json("data.json")
#set document(title: "דוח משמרות " + d.month_label)
#set page(
  paper: "a4",
  margin: (x: 1.5cm, y: 1.7cm),
  footer: context align(center, text(size: 8pt, fill: luma(110))[
    הערכה בלבד, לא ייעוץ מס · עמוד #box(text(dir: ltr, counter(page).display()))
  ]),
)
#set text(font: ("Noto Sans Hebrew", "Noto Sans"), lang: "he", dir: rtl, size: 9.5pt, fallback: false)
#set table(stroke: 0.5pt + luma(170), inset: 5pt)
#show table.cell.where(y: 0): set text(weight: "bold")

#let n(x) = box(text(dir: ltr, x))
#let months = ("ינואר", "פברואר", "מרץ", "אפריל", "מאי", "יוני", "יולי", "אוגוסט", "ספטמבר", "אוקטובר", "נובמבר", "דצמבר")
#let weekdays = ("א׳", "ב׳", "ג׳", "ד׳", "ה׳", "ו׳", "ש׳")
#let section(title) = block(above: 14pt, below: 6pt, text(size: 12pt, weight: "bold", title))

#align(center, text(size: 17pt, weight: "bold")[דוח משמרות חודשי])
#align(center, text(size: 13pt)[#months.at(d.month - 1) #n(str(d.year))])
#align(center, text(size: 8.5pt, fill: luma(90))[כל הסכומים הם הערכה בלבד. גרסת פרמטרים: #n(d.params_version)])

#section[משמרות]
#if d.shifts.len() == 0 [
  אין משמרות בחודש זה.
] else {
  table(
    columns: (auto, auto, 1fr, auto, auto, auto, auto),
    align: (right, center, right, center, center, center, center),
    table.header([תאריך], [יום], [מקום עבודה], [התחלה], [סיום], [הפסקה], [שעות]),
    ..d.shifts.map(s => (
      n(s.date), weekdays.at(s.weekday), s.workplace, n(s.start), n(s.end), n(s.break), n(s.hours),
    )).flatten(),
  )
  [סה״כ שעות: #n(d.total_hours)]
}

#section[לפי מקום עבודה]
#if d.workplaces.len() == 0 [
  אין הכנסה בחודש זה.
] else {
  table(
    columns: (1fr, auto, auto, auto, auto, auto),
    align: (right, center, left, left, left, left),
    table.header([מקום עבודה], [שעות], [ברוטו משכר], [בונוסים], [נסיעות], [סה״כ ברוטו]),
    ..d.workplaces.map(w => (
      w.name, n(w.hours), n(w.wages), n(w.bonuses), n(w.travel), n(w.gross),
    )).flatten(),
  )
}

#section[הערכת נטו (כל מקומות העבודה יחד)]
#if d.estimate == none [
  לא הוזנו נקודות זיכוי לשנת #n(str(d.year)), לכן אין הערכת נטו.
] else {
  let e = d.estimate
  table(
    columns: (auto, auto),
    align: (right, left),
    [ברוטו כולל], n(e.gross),
    [מס הכנסה (הערכה)], n(e.income_tax),
    [ביטוח לאומי (הערכה)], n(e.national_insurance),
    [מס בריאות (הערכה)], n(e.health_tax),
    [סה״כ ניכויים (הערכה)], n(e.total_deductions),
    table.cell(fill: luma(235))[*נטו (הערכה)*], table.cell(fill: luma(235), n(text(weight: "bold", e.net))),
  )
  [נקודות זיכוי: #n(e.credit_points)]
}

#if d.day_marks.len() > 0 {
  section[ימי חופשה ומחלה]
  table(
    columns: (auto, auto, 1fr, 2fr),
    align: right,
    table.header([תאריך], [סוג], [מקום עבודה], [הערה]),
    ..d.day_marks.map(m => (
      n(m.date), if m.kind == "sick" [מחלה] else [חופשה], m.workplace, m.note,
    )).flatten(),
  )
}

#if d.unverified {
  v(10pt)
  text(size: 8pt, fill: luma(90))[חלק מהפרמטרים בחישוב טרם אומתו מול מקור רשמי.]
}
