//! Deterministic filler-word removal: standalone "um", "uh", "er" and friends, dropped before
//! any language model sees the text.

const FILLERS: [&str; 8] = ["um", "umm", "uh", "uhh", "erm", "er", "ah", "hmm"];

const TRAILING: [char; 7] = [',', '.', ';', ':', '!', '?', '…'];
const TERMINAL: [char; 4] = ['.', '!', '?', '…'];

fn is_filler(core: &str) -> bool {
    FILLERS.iter().any(|f| f.eq_ignore_ascii_case(core))
}

fn ends_sentence(word: &str) -> bool {
    word.ends_with(TERMINAL)
}

fn capitalise(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(c) if c.is_lowercase() => c.to_uppercase().chain(chars).collect(),
        _ => word.to_owned(),
    }
}

fn close_sentence(prev: &mut String, mark: char) {
    if !ends_sentence(prev) {
        let keep = prev.trim_end_matches([',', ';', ':']).len();
        prev.truncate(keep);
        prev.push(mark);
    }
}

/// Removes standalone filler words, with the commas and periods that hung off them. Words that
/// merely contain a filler ("umbrella", "her") are untouched. A filler that opened a sentence
/// hands its capital to the next word; one that ended a sentence moves its full stop back.
pub fn remove_fillers(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut at_start = true;
    let mut capital_owed = false;
    let mut end_mark: Option<char> = None;
    for word in text.split_whitespace() {
        let core = word.trim_end_matches(TRAILING);
        if !core.is_empty() && is_filler(core) {
            capital_owed |= at_start;
            if word.ends_with(',')
                && let Some(prev) = out.last_mut()
                && prev.ends_with(',')
            {
                prev.pop();
            }
            if let Some(t) = word[core.len()..].chars().find(|c| TERMINAL.contains(c)) {
                end_mark = Some(t);
            }
            continue;
        }
        if let Some(mark) = end_mark.take()
            && let Some(prev) = out.last_mut()
        {
            close_sentence(prev, mark);
            capital_owed = true;
        }
        let word = if capital_owed {
            capitalise(word)
        } else {
            word.to_owned()
        };
        capital_owed = false;
        at_start = ends_sentence(&word);
        out.push(word);
    }
    if let Some(mark) = end_mark
        && let Some(prev) = out.last_mut()
    {
        close_sentence(prev, mark);
    }
    out.join(" ")
}

#[cfg(test)]
mod tests {
    use super::remove_fillers;

    #[test]
    fn table() {
        let cases = [
            ("Uh, I think so", "I think so"),
            ("Uh I think so", "I think so"),
            ("um hello there", "Hello there"),
            ("I was, um, thinking", "I was thinking"),
            ("I'll be, um, late", "I'll be late"),
            ("I'll be, um. Then", "I'll be. Then"),
            ("I think, um I guess", "I think, I guess"),
            ("so um, I think", "so I think"),
            ("a, um, uh, b", "a b"),
            ("I was um thinking", "I was thinking"),
            ("so uhh yes", "so yes"),
            ("well, erm, okay", "well okay"),
            ("it is, er, fine", "it is fine"),
            ("Ah. That works", "That works"),
            ("Hmm, maybe", "Maybe"),
            ("hmm... maybe", "Maybe"),
            ("It was fine. Um, next up", "It was fine. Next up"),
            ("It was fine, uh. Next up", "It was fine. Next up"),
            ("Okay um.", "Okay."),
            ("The umbrella is her hummus", "The umbrella is her hummus"),
            ("UM yes UH no", "Yes no"),
            ("a  um,  b", "a b"),
            ("um uh um", ""),
            ("", ""),
            ("Hello world.", "Hello world."),
            ("um's and ah-ha", "um's and ah-ha"),
        ];
        for (input, want) in cases {
            assert_eq!(remove_fillers(input), want, "input: {input:?}");
        }
    }
}
