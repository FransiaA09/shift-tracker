// Monthly report spike. All user text arrives as data from data.json; nothing is spliced into markup.
#let d = json("data.json")
#set page(paper: "a4", margin: 2cm)
#set text(font: ("Noto Sans Hebrew", "Noto Sans"), lang: "he", dir: rtl, size: 11pt, fallback: false)

// Numbers, times and amounts are isolated LTR runs so bidi cannot reorder them.
#let n(x) = box(text(dir: ltr, x))

#align(center, text(size: 18pt, weight: "bold", d.title))
#v(4pt)
#align(center)[#d.period_label]
#v(10pt)

#text(weight: "bold")[מקום עבודה: ] #d.workplace

#v(6pt)
#table(
  columns: (auto, auto, auto, auto, auto),
  align: center,
  table.header([*תאריך*], [*שעות*], [*משך*], [*דרג*], [*סכום*]),
  ..d.rows.map(r => (n(r.date), n(r.time), n(r.duration), n(r.tier), n(r.amount))).flatten()
)

#v(8pt)
#text(weight: "bold")[התאמה: ] #n(d.adjustment)

#text(weight: "bold")[סה״כ ברוטו (הערכה): ] #n(d.total)
