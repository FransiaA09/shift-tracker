//! One-time offline recovery phrase (D6, ADR-0003 format A).
//!
//! 26 Crockford base32 characters = 130 bits from the OS CSPRNG, shown in groups of four
//! (`7KQ2-…`). Stored only as an Argon2id hash of the canonical form (26 upper-case characters,
//! no separators). Input is normalised before hashing: case folded, separators dropped and the
//! look-alikes `O` → `0`, `I`/`L` → `1` mapped, as Crockford's alphabet specifies.

/// Crockford base32 alphabet (no I, L, O, U).
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// Characters in a phrase.
pub const PHRASE_LEN: usize = 26;
/// Longest input accepted before normalisation (separators and spaces included).
pub const MAX_INPUT_CHARS: usize = 64;
const GROUP: usize = 4;

/// A freshly generated phrase in canonical form. `Debug` never shows it.
pub struct Phrase(String);

impl Phrase {
    /// Draws 26 symbols from the OS CSPRNG. Each symbol is the low 5 bits of a random byte;
    /// 256 is a multiple of 32, so every symbol is uniform (no modulo bias).
    ///
    /// # Errors
    /// The OS random source failed.
    pub fn generate() -> Result<Self, getrandom::Error> {
        let mut bytes = [0u8; PHRASE_LEN];
        getrandom::fill(&mut bytes)?;
        let canonical = bytes
            .iter()
            .map(|b| char::from(ALPHABET[usize::from(b & 0x1f)]))
            .collect();
        bytes.fill(0);
        Ok(Self(canonical))
    }

    /// The canonical form (what is hashed).
    #[must_use]
    pub fn canonical(&self) -> &str {
        &self.0
    }

    /// The form shown to the owner once: groups of four joined by `-`.
    #[must_use]
    pub fn display(&self) -> String {
        let mut out = String::with_capacity(PHRASE_LEN + PHRASE_LEN / GROUP);
        for (i, c) in self.0.chars().enumerate() {
            if i > 0 && i % GROUP == 0 {
                out.push('-');
            }
            out.push(c);
        }
        out
    }
}

impl std::fmt::Debug for Phrase {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Phrase(<redacted>)")
    }
}

/// Canonical form of typed input, or `None` when it cannot be a phrase.
#[must_use]
pub fn normalize(input: &str) -> Option<String> {
    if input.chars().count() > MAX_INPUT_CHARS {
        return None;
    }
    let mut out = String::with_capacity(PHRASE_LEN);
    for c in input.chars() {
        let c = match c.to_ascii_uppercase() {
            ' ' | '-' | '_' | '.' | '\u{2010}'..='\u{2015}' => continue,
            'O' => '0',
            'I' | 'L' => '1',
            c if u8::try_from(c).is_ok_and(|b| ALPHABET.contains(&b)) => c,
            _ => return None,
        };
        out.push(c);
    }
    (out.len() == PHRASE_LEN).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_phrases_are_26_crockford_symbols_and_differ() {
        let a = Phrase::generate().unwrap();
        let b = Phrase::generate().unwrap();
        assert_eq!(a.canonical().len(), PHRASE_LEN);
        assert!(a.canonical().bytes().all(|c| ALPHABET.contains(&c)));
        assert_ne!(a.canonical(), b.canonical());
        assert!(!format!("{a:?}").contains(a.canonical()));
    }

    #[test]
    fn display_groups_by_four_and_round_trips() {
        let p = Phrase("0123456789ABCDEFGHJKMNPQRS".to_owned());
        assert_eq!(p.display(), "0123-4567-89AB-CDEF-GHJK-MNPQ-RS");
        assert_eq!(normalize(&p.display()).as_deref(), Some(p.canonical()));
    }

    #[test]
    fn input_is_case_folded_and_look_alikes_are_mapped() {
        assert_eq!(
            normalize("o123 4567 89ab cdef ghjk mnpq rs").as_deref(),
            Some("0123456789ABCDEFGHJKMNPQRS")
        );
        assert_eq!(
            normalize("0i2l-4567-89AB-CDEF-GHJK-MNPQ-RS").as_deref(),
            Some("0121456789ABCDEFGHJKMNPQRS")
        );
    }

    #[test]
    fn wrong_length_or_symbols_are_refused() {
        assert_eq!(normalize("0123-4567"), None);
        assert_eq!(normalize("0123-4567-89AB-CDEF-GHJK-MNPQ-RSU"), None);
        assert_eq!(normalize("0123-4567-89AB-CDEF-GHJK-MNPQ-R!"), None);
        assert_eq!(normalize(&"0".repeat(MAX_INPUT_CHARS + 1)), None);
    }
}
