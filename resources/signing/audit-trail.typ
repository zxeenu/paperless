// The audit-trail pages of a signed copy (`signing::typeset`). Everything shown comes from
// data.json as plain strings, which Typst writes out as text and never runs as markup.
#let data = json("data.json")
#let rtl-text = data.rtl
#let grey = luma(105)
#let label-width = 130pt
// Latin first in both directions: the Thaana fonts carry Latin letters too, but poorer ones.
#let thaana = ("MV Faseyha", "Faruma")
#let latin = ("Noto Sans",)
#let mono = ("Noto Sans Mono",) + latin + thaana

#set document(title: data.title)
#set page(
  paper: "a4",
  margin: (x: 50pt, top: 50pt, bottom: 60pt),
  footer: context {
    set text(size: 7.5pt, fill: grey)
    data.footer
    h(1fr)
    text(dir: ltr, counter(page).display("1 / 1", both: true))
  },
)
#set text(
  font: latin + thaana,
  size: 9pt,
  lang: data.language,
  dir: if rtl-text { rtl } else { ltr },
)
#set par(leading: if rtl-text { 0.95em } else { 0.6em }, justify: false)

#let heading-block(size, gap, body) = block(
  above: gap,
  below: 6pt,
  sticky: true,
  text(weight: "bold", size: size, body),
)

#let field(label, value, monospace) = block(
  above: 5pt,
  below: 0pt,
  breakable: false,
  grid(
    columns: (label-width, 1fr),
    column-gutter: 8pt,
    text(fill: grey, label),
    // A box keeps ids and hashes left to right while lining them up with the rest.
    if monospace { box(text(font: mono, size: 8.5pt, dir: ltr, value)) } else { value },
  ),
)

#heading-block(18pt, 0pt, data.title)
#text(fill: grey, data.subtitle)

#for section in data.sections {
  heading-block(12pt, 22pt, section.heading)
  for entry in section.entries {
    if type(entry) == str {
      // A variant with no data; none exist today.
    } else if "Field" in entry {
      let f = entry.Field
      field(f.label, f.value, f.mono)
    } else if "PageCount" in entry {
      // Filled in before rendering, once the pages are counted.
      let f = entry.PageCount
      field(f.label, f.at("value", default: none), false)
    } else if "Subheading" in entry {
      heading-block(10pt, 14pt, entry.Subheading)
    } else if "Note" in entry {
      block(above: 8pt, text(size: 8pt, fill: grey, entry.Note))
    } else if "Event" in entry {
      let e = entry.Event
      block(
        above: 10pt,
        below: 0pt,
        breakable: false,
        grid(
          columns: (label-width, 1fr),
          column-gutter: 8pt,
          {
            set text(font: mono, size: 7.5pt, fill: grey)
            box(text(dir: ltr, e.at))
            if e.at("local", default: none) != none {
              linebreak()
              box(text(dir: ltr, e.local))
            }
          },
          {
            text(weight: "bold", e.title)
            for detail in e.details {
              linebreak()
              text(size: 8.5pt, fill: grey, detail)
            }
          },
        ),
      )
    }
  }
}
