pub const DEMO: &str = "um so I think we should move the Storm release to Friday so the Mac pass has time to finish and can you ping Dewansh about it";

// Slint cannot measure text, so lines wrap on a character budget sized for 1100 pt at 20 pt.
const MAX_CHARS: usize = 88;
const FADED_WORDS: usize = 2;

#[derive(Default, Clone, PartialEq, Debug)]
pub struct Line {
    pub head: String,
    pub tail: String,
}

fn wrap<'a>(words: &[&'a str]) -> Vec<Vec<&'a str>> {
    let mut lines: Vec<Vec<&str>> = Vec::new();
    let mut len = 0;
    for word in words {
        let fits = !lines.is_empty() && len + 1 + word.len() <= MAX_CHARS;
        if fits {
            len += 1 + word.len();
            lines.last_mut().unwrap().push(word);
        } else {
            len = word.len();
            lines.push(vec![word]);
        }
    }
    lines
}

pub fn visible_lines(words: &[&str]) -> Vec<Line> {
    let lines = wrap(words);
    let skip = lines.len().saturating_sub(2);
    let last = lines.len().saturating_sub(1);
    lines
        .iter()
        .enumerate()
        .skip(skip)
        .map(|(i, line)| {
            let split = if i == last {
                line.len().saturating_sub(FADED_WORDS)
            } else {
                line.len()
            };
            let head = line[..split].join(" ");
            let mut tail = line[split..].join(" ");
            if !head.is_empty() && !tail.is_empty() {
                tail.insert(0, ' ');
            }
            Line { head, tail }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fades_newest_two_words() {
        let lines = visible_lines(&["um", "so", "I", "think"]);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].head, "um so");
        assert_eq!(lines[0].tail, " I think");
    }

    #[test]
    fn keeps_two_lines() {
        let words: Vec<&str> = DEMO.split(' ').collect();
        let lines = visible_lines(&words);
        assert!(lines.len() <= 2);
        assert!(lines.last().unwrap().tail.ends_with("it"));
    }
}
