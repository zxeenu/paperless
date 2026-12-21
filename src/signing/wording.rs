//! The words of the audit trail in the language it's written in. Phrases are looked up by their
//! English, with `{0}`, `{1}`… where values go; a language without a phrase (any but Dhivehi
//! today) keeps the English. The Dhivehi is a first draft: have it reviewed by someone fluent in
//! formal Dhivehi before signed copies rely on it, as the trail is evidence.

/// The language a trail is written in.
pub struct Wording {
    pub code: String,
    pub rtl: bool,
}

impl Wording {
    pub fn english() -> Self {
        Self {
            code: "en".to_string(),
            rtl: false,
        }
    }

    /// The language of the request being handled, for pages that show the trail's words.
    pub fn current() -> Self {
        let code = crate::i18n::current();
        Self {
            code: code.to_string(),
            rtl: crate::i18n::rtl(code),
        }
    }

    /// `english` in this language.
    pub fn say(&self, english: &'static str) -> &'static str {
        match self.code.as_str() {
            "dv" => dhivehi(english).unwrap_or(english),
            _ => english,
        }
    }

    /// `english` in this language, with `values` in place of `{0}`, `{1}`…, each kept in its
    /// own direction in a right-to-left trail.
    pub fn fill(&self, english: &'static str, values: &[&str]) -> String {
        let isolated: Vec<String> = values.iter().map(|value| self.isolate(value)).collect();
        let values: Vec<&str> = isolated.iter().map(String::as_str).collect();
        fill(self.say(english), &values)
    }

    /// `text` set apart from the text around it in a right-to-left trail, so its own direction
    /// decides how it reads: a time, email or ID inside Dhivehi keeps its order.
    pub fn isolate(&self, text: &str) -> String {
        if self.rtl && !text.is_empty() {
            format!("\u{2068}{text}\u{2069}")
        } else {
            text.to_string()
        }
    }
}

/// `template` with `values` in place of `{0}`, `{1}`…, in one pass, so a value that itself
/// contains `{1}` stays as it is.
pub fn fill(template: &str, values: &[&str]) -> String {
    let mut filled = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        filled.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let index = after
            .find('}')
            .and_then(|end| Some((end, after[..end].parse::<usize>().ok()?)));
        match index.and_then(|(end, index)| Some((end, values.get(index)?))) {
            Some((end, value)) => {
                filled.push_str(value);
                rest = &after[end + 1..];
            }
            None => {
                filled.push('{');
                rest = after;
            }
        }
    }
    filled.push_str(rest);
    filled
}

fn dhivehi(english: &str) -> Option<&'static str> {
    Some(match english {
        "Audit trail" => "އޮޑިޓް ޓްރެއިލް",
        "How “{0}” was approved: the workflow, the document, who signed it, and every recorded event, oldest first. {1}" => {
            "“{0}” ތާއީދުކުރެވުނު ގޮތް: ވޯކްފްލޯ، ލިޔުން، ސޮއިކުރި ފަރާތްތައް، އަދި ރެކޯޑުކުރެވުނު ކޮންމެ ހާދިސާއެއް، އެންމެ ކުރިން ހިނގި ހާދިސާއިން ފެށިގެން. {1}"
        }
        "Times are UTC, with the organization's time ({0}) beside them." => {
            "ވަގުތުތައް ލިޔެވިފައިވަނީ UTC އިން، މުއައްސަސާގެ ވަގުތު ({0}) އޭގެ ބަރާބަރުގައި."
        }
        "Times are UTC." => "ވަގުތުތައް ލިޔެވިފައިވަނީ UTC އިން.",
        "Paperless audit trail · workflow {0}" => "Paperless އޮޑިޓް ޓްރެއިލް · ވޯކްފްލޯ {0}",

        "Workflow" => "ވޯކްފްލޯ",
        "Name" => "ނަން",
        "Workflow ID" => "ވޯކްފްލޯ އައިޑީ",
        "Type" => "ބާވަތް",
        "Electronic signature" => "އިލެކްޓްރޯނިކް ސޮއި",
        "Organization" => "މުއައްސަސާ",
        "Created by" => "ހެދި ފަރާތް",
        "Created" => "ހެދި ތާރީޚު",
        "Started" => "ފެށި ތާރީޚު",
        "Approved" => "ތާއީދުކުރެވުނު ތާރީޚު",

        "Original document" => "އަސްލު ލިޔުން",
        "File name" => "ފައިލުގެ ނަން",
        "Document ID" => "ލިޔުމުގެ އައިޑީ",
        "Pages" => "ސަފްޙާ",
        "To check that a copy is this signed copy, open {0} and choose the file." => {
            "ކޮޕީއަކީ ސޮއިކުރެވިފައިވާ މި ކޮޕީކަން ބަލަން، {0} ހުޅުވައިގެން އެ ފައިލު ހޮއްވަވާ."
        }
        "{pages}, followed by this audit trail" => "{pages}، އޭގެ ފަހުގައި މި އޮޑިޓް ޓްރެއިލް",
        "The original is kept unchanged. This signed copy's own SHA-256 is recorded with the workflow in Paperless; a file can't contain its own hash." => {
            "އަސްލު ލިޔުމަށް އެއްވެސް ބަދަލެއް ނުގެނެވޭ. ސޮއިކުރެވިފައިވާ މި ކޮޕީގެ SHA-256 ރައްކާކުރެވިފައިވަނީ Paperless ގައި ވޯކްފްލޯއާއެކު؛ ފައިލެއްގެ ތެރޭގައި އެ ފައިލެއްގެ ހޭޝް ހިމެނޭކަށް ނެތް."
        }

        "Signatories" => "ސޮއިކުރާ ފަރާތްތައް",
        "Level {0}" => "ލެވެލް {0}",
        "Level {0}: {1}" => "ލެވެލް {0}: {1}",
        "Signatory" => "ސޮއިކުރާ ފަރާތް",
        "Decision" => "ނިންމުން",
        "Pending at {0}" => "މަޑުކުރަނީ · {0}",
        "Approved at {0}" => "ތާއީދުކުރި · {0}",
        "Rejected at {0}" => "ރަދުކުރި · {0}",
        "Identity confirmed" => "ފަރާތް ކަށަވަރުކުރުން",
        "With a two-factor code" => "ޓޫ-ފެކްޓަރ ކޯޑަކުން",
        "With their password" => "ޕާސްވޯޑުން",
        "No, only signed in" => "ނޫން، ސައިން އިން ވެފައި ހުރުން އެކަނި",
        "Signature SHA-256" => "ސޮއިގެ SHA-256",

        "Events" => "ހާދިސާތައް",
        "{0} created the workflow" => "{0} ވޯކްފްލޯ ހެދި",
        "{0} changed the draft" => "{0} ޑްރާފްޓަށް ބަދަލު ގެނައި",
        "{0} placed the signature boxes" => "{0} ސޮއި ކުރާނެ ބޮކްސްތައް ބެހެއްޓި",
        "{0} added a signatory" => "{0} ސޮއިކުރާ ފަރާތެއް އިތުރުކުރި",
        "{0} removed a signatory" => "{0} ސޮއިކުރާ ފަރާތެއް ނަގާލި",
        "{0} started the workflow" => "{0} ވޯކްފްލޯ ފެށި",
        "{0} approved and signed" => "{0} ތާއީދުކޮށް ސޮއިކުރި",
        "{0} rejected the document" => "{0} ލިޔުން ރަދުކުރި",
        "{0} completed a level, and the next one started" => "{0} ލެވެލެއް ނިންމި، އަދި ދެން އޮތް ލެވެލް ފެށުނު",
        "{0} gave the final approval" => "{0} ފައިނަލް ތާއީދު ދިން",
        "{0} made the signed copy" => "{0} ސޮއިކުރެވިފައިވާ ކޮޕީ ހެދި",
        "{0} reminded a signatory" => "{0} ސޮއިކުރާ ފަރާތަކަށް ހަނދާންކޮށްދިނި",
        "{0} discarded the draft" => "{0} ޑްރާފްޓް ދޫކޮށްލި",
        "{0} recalled the workflow" => "{0} ވޯކްފްލޯ ރިކޯލްކުރި",
        "{0} cancelled the workflow" => "{0} ވޯކްފްލޯ ބާތިލުކުރި",
        "{0} asked to recall the workflow" => "{0} ވޯކްފްލޯ ރިކޯލްކުރަން އެދުނު",
        "{0} approved the recall" => "{0} ރިކޯލަށް ތާއީދުކުރި",
        "{0} refused the recall, so the workflow carries on" => "{0} ރިކޯލް ރަދުކުރި، ވީމާ ވޯކްފްލޯ ކުރިއަށް ދަނީ",
        "{0} withdrew the recall request" => "{0} ރިކޯލަށް އެދުން ނަގާލި",
        "{0} couldn't make the signed copy" => "{0} އަށް ސޮއިކުރެވިފައިވާ ކޮޕީ ނުހެދުނު",
        "A signatory's deadline passed" => "ސޮއިކުރާ ފަރާތެއްގެ ސުންގަޑި ފަހަނައެޅުނު",
        "{0} {1}" => "{0} {1}",
        "{0} <{1}>" => "{0} <{1}>",
        "{0}" => "{0}",
        "{0}: {1}" => "{0}: {1}",
        "Done by {0} <{1}>, impersonating them" => "މިކަން ކުރީ {0} <{1}>، މި ފަރާތުގެ ނަމުގައި",
        "From {0} · {1}" => "{0} އިން · {1}",
        "From {0}" => "{0} އިން",

        "Named “{0}”" => "ނަމަކީ “{0}”",
        "Renamed from “{0}” to “{1}”" => "ނަން “{0}” އިން “{1}” އަށް ބަދަލުކުރެވުނު",
        "Reason: {0}" => "ސަބަބު: {0}",
        "Deadline {0}" => "ސުންގަޑި {0}",
        "Identity confirmed with a two-factor code" => "ޓޫ-ފެކްޓަރ ކޯޑަކުން ފަރާތް ކަށަވަރުކުރެވުނު",
        "Identity confirmed with their password" => "ޕާސްވޯޑުން ފަރާތް ކަށަވަރުކުރެވުނު",
        "Typed “{0}” on page {1}" => "ސަފްޙާ {1} ގައި “{0}” ލިޔުނު",
        "Levels: {0} → {1}" => "ލެވެލްތައް: {0} → {1}",
        "Level {0} renamed from “{1}” to “{2}”" => "ލެވެލް {0} ގެ ނަން “{1}” އިން “{2}” އަށް ބަދަލުކުރެވުނު",
        "Level {0}: time to sign changed from {1} to {2}" => "ލެވެލް {0}: ސޮއިކުރަން ދީފައިވާ މުއްދަތު {1} އިން {2} އަށް ބަދަލުކުރެވުނު",
        "{0}: {1} to sign" => "{0}: ސޮއިކުރަން {1}",
        "{0} day" => "{0} ދުވަސް",
        "{0} days" => "{0} ދުވަސް",
        "no limit" => "މުއްދަތެއް ނެތް",
        "Added {0} to level {1}" => "{0} ލެވެލް {1} އަށް އިތުރުކުރެވުނު",
        "Removed {0} from level {1}" => "{0} ލެވެލް {1} އިން ނަގާލެވުނު",
        "Moved {0} from level {1} to level {2}" => "{0} ލެވެލް {1} އިން ލެވެލް {2} އަށް ބަދަލުކުރެވުނު",
        "{0}: {1} box (was {2})" => "{0}: ބޮކްސް {1} (ކުރިން {2})",
        "{0}: {1} boxes (was {2})" => "{0}: ބޮކްސް {1} (ކުރިން {2})",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_go_in_once_and_are_never_read_as_placeholders() {
        assert_eq!(fill("{0} at {1}", &["{1}", "noon"]), "{1} at noon");
        assert_eq!(fill("{pages} and {0}", &["x"]), "{pages} and x");
        assert_eq!(fill("{2}", &["x"]), "{2}");
    }

    #[test]
    fn dhivehi_has_its_phrases_and_other_languages_keep_the_english() {
        let dhivehi = Wording {
            code: "dv".to_string(),
            rtl: true,
        };
        assert_eq!(dhivehi.fill("Level {0}", &["2"]), "ލެވެލް \u{2068}2\u{2069}");
        assert_eq!(dhivehi.say("Not a phrase"), "Not a phrase");
        assert_eq!(Wording::english().fill("Level {0}", &["2"]), "Level 2");
    }
}
